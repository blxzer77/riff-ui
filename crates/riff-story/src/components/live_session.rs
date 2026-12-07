use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, Hsla, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Window, div, px, rgb,
};
use riff_ui::live_session::{
    AgentSteeringStatus, ContextItem, ContextModelIcon, ContextPart, LiveSession, LiveSessionPin,
    SessionContext, SessionStep, SteerNote, SteerPicked, SteerStepStatus, StreamAgent,
    StreamAttachment, StreamAttachmentKind, StreamBrandLogo, StreamDetailItem, StreamDetails,
    StreamFact, StreamIcon, StreamMessage, StreamMessageKind,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "task",
    "agents",
    "messages",
    "steps",
    "context",
    "status",
    "elapsedMs",
    "startedOffsetMs",
    "live",
    "logos",
    "focusAgent",
    "composer",
    "canPause",
    "canResume",
    "maxHeight",
    "width",
];

const AGENT_PROPS: &[&str] = &["id", "name", "model", "avatar"];
const MSG_PROPS: &[&str] = &[
    "id",
    "from",
    "to",
    "kind",
    "text",
    "at",
    "replyTo",
    "typing",
    "attachments",
    "details",
];
const ATT_PROPS: &[&str] = &["label", "kind", "preview", "meta"];
const DETAILS_PROPS: &[&str] = &["facts", "items"];
const FACT_PROPS: &[&str] = &["label", "value"];
const DETAIL_ITEM_PROPS: &[&str] = &["label", "detail", "icon"];
const STEP_PROPS: &[&str] = &[
    "id",
    "title",
    "status",
    "agent",
    "durationMs",
    "elapsedMs",
    "notes",
];
const NOTE_PROPS: &[&str] = &["id", "text", "picked"];
const CONTEXT_PROPS: &[&str] = &["limit", "model", "modelIcon", "parts"];
const PART_PROPS: &[&str] = &[
    "id", "label", "tokens", "items", "locked", "compact", "color",
];
const CTX_ITEM_PROPS: &[&str] = &["id", "label", "tokens"];

fn parse_icon(name: &str) -> StreamIcon {
    if let Some(brand) = StreamBrandLogo::from_name(name) {
        StreamIcon::Brand(brand)
    } else {
        StreamIcon::Svg(format!("icons/{name}.svg").into())
    }
}

fn parse_msg_kind(s: &str) -> Result<StreamMessageKind, String> {
    match s {
        "ask" => Ok(StreamMessageKind::Ask),
        "reply" => Ok(StreamMessageKind::Reply),
        "handoff" => Ok(StreamMessageKind::Handoff),
        "share" => Ok(StreamMessageKind::Share),
        "question" => Ok(StreamMessageKind::Question),
        "spawn" => Ok(StreamMessageKind::Spawn),
        other => Err(format!("unknown live-session message kind {other:?}")),
    }
}

fn parse_att_kind(s: &str) -> Result<StreamAttachmentKind, String> {
    match s {
        "file" => Ok(StreamAttachmentKind::File),
        "folder" => Ok(StreamAttachmentKind::Folder),
        "table" => Ok(StreamAttachmentKind::Table),
        "tool" => Ok(StreamAttachmentKind::Tool),
        "link" => Ok(StreamAttachmentKind::Link),
        other => Err(format!("unknown live-session attachment kind {other:?}")),
    }
}

fn parse_agent(p: &Props) -> Result<StreamAgent, String> {
    if let Some(unknown) = p.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown live-session agent prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("agent.id must be a string")?;
    let name = p.str("name").ok_or("agent.name must be a string")?;
    let mut ag = StreamAgent::new(id.to_owned(), name.to_owned());
    if let Some(model) = p.str("model") {
        ag = ag.model(model.to_owned());
    }
    if let Some(av) = p.str("avatar") {
        ag = ag.avatar(parse_icon(av));
    }
    Ok(ag)
}

fn parse_attachment(p: &Props) -> Result<StreamAttachment, String> {
    if let Some(unknown) = p.keys().find(|k| !ATT_PROPS.contains(k)) {
        return Err(format!("unknown live-session attachment prop {unknown:?}"));
    }
    let label = p.str("label").ok_or("attachment.label must be a string")?;
    let mut att = StreamAttachment::new(label.to_owned());
    if let Some(kind) = p.str("kind") {
        att = att.kind(parse_att_kind(kind)?);
    }
    if let Some(preview) = p.str("preview") {
        att = att.preview(preview.to_owned());
    }
    if let Some(meta) = p.str("meta") {
        att = att.meta(meta.to_owned());
    }
    Ok(att)
}

fn parse_details(p: &Props) -> Result<StreamDetails, String> {
    if let Some(unknown) = p.keys().find(|k| !DETAILS_PROPS.contains(k)) {
        return Err(format!("unknown live-session details prop {unknown:?}"));
    }
    let mut out = StreamDetails::new();
    if let Some(facts) = p.objects("facts") {
        let mut parsed = Vec::with_capacity(facts.len());
        for f in &facts {
            if let Some(unknown) = f.keys().find(|k| !FACT_PROPS.contains(k)) {
                return Err(format!("unknown live-session fact prop {unknown:?}"));
            }
            let lbl = f.str("label").ok_or("fact.label must be a string")?;
            let val = f.str("value").ok_or("fact.value must be a string")?;
            parsed.push(StreamFact::new(lbl.to_owned(), val.to_owned()));
        }
        out = out.facts(parsed);
    }
    if let Some(items) = p.objects("items") {
        let mut parsed = Vec::with_capacity(items.len());
        for it in &items {
            if let Some(unknown) = it.keys().find(|k| !DETAIL_ITEM_PROPS.contains(k)) {
                return Err(format!("unknown live-session detail item prop {unknown:?}"));
            }
            let lbl = it
                .str("label")
                .ok_or("detail item.label must be a string")?;
            let mut item = StreamDetailItem::new(lbl.to_owned());
            if let Some(det) = it.str("detail") {
                item = item.detail(det.to_owned());
            }
            if let Some(ic) = it.str("icon") {
                item = item.icon(parse_icon(ic));
            }
            parsed.push(item);
        }
        out = out.items(parsed);
    }
    Ok(out)
}

fn parse_message(p: &Props) -> Result<StreamMessage, String> {
    if let Some(unknown) = p.keys().find(|k| !MSG_PROPS.contains(k)) {
        return Err(format!("unknown live-session message prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("message.id must be a string")?;
    let from = p.str("from").ok_or("message.from must be a string")?;
    let to: Vec<String> = p
        .strings("to")
        .ok_or("message.to must be a string or array of strings")?
        .into_iter()
        .map(ToOwned::to_owned)
        .collect();
    let kind = parse_msg_kind(p.str("kind").unwrap_or("share"))?;
    let text = p.str("text").unwrap_or("");

    let mut msg = StreamMessage::new(id.to_owned(), from.to_owned(), to, kind, text.to_owned())
        .typing(p.bool("typing"));

    if let Some(at) = p.str("at") {
        msg = msg.at(at.to_owned());
    }
    if let Some(reply_to) = p.str("replyTo") {
        msg = msg.reply_to(reply_to.to_owned());
    }
    if let Some(atts) = p.objects("attachments") {
        let parsed = atts
            .iter()
            .map(parse_attachment)
            .collect::<Result<Vec<_>, _>>()?;
        msg = msg.attachments(parsed);
    }
    if let Some(det) = p.object("details") {
        msg = msg.details(parse_details(&det)?);
    }
    Ok(msg)
}

fn parse_note(p: &Props) -> Result<SteerNote, String> {
    if let Some(unknown) = p.keys().find(|k| !NOTE_PROPS.contains(k)) {
        return Err(format!("unknown live-session note prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("note.id must be a string")?;
    let text = p.str("text").ok_or("note.text must be a string")?;
    let mut note = SteerNote::new(id.to_owned(), text.to_owned());
    if let Some(picked) = p.str("picked") {
        let parsed = match picked {
            "next" => SteerPicked::Next,
            "now" => SteerPicked::Now,
            other => return Err(format!("unknown live-session note.picked {other:?}")),
        };
        note = note.picked(parsed);
    }
    Ok(note)
}

fn parse_step(p: &Props) -> Result<SessionStep, String> {
    if let Some(unknown) = p.keys().find(|k| !STEP_PROPS.contains(k)) {
        return Err(format!("unknown live-session step prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("step.id must be a string")?;
    let title = p.str("title").ok_or("step.title must be a string")?;
    let status = match p.str("status").unwrap_or("pending") {
        "done" => SteerStepStatus::Done,
        "active" => SteerStepStatus::Active,
        "pending" => SteerStepStatus::Pending,
        other => return Err(format!("unknown live-session step.status {other:?}")),
    };
    let mut step = SessionStep::new(id.to_owned(), title.to_owned()).status(status);
    if let Some(agent) = p.str("agent") {
        step = step.agent(agent.to_owned());
    }
    if let Some(ms) = p.i64("durationMs") {
        step = step.duration_ms(ms.max(0) as u64);
    }
    if let Some(ms) = p.i64("elapsedMs") {
        step = step.elapsed_ms(ms.max(0) as u64);
    }
    if let Some(notes) = p.objects("notes") {
        let parsed = notes
            .iter()
            .map(parse_note)
            .collect::<Result<Vec<_>, _>>()?;
        step = step.notes(parsed);
    }
    Ok(step)
}

fn parse_hex_color(raw: &str) -> Result<Hsla, String> {
    let hex_str = raw
        .strip_prefix('#')
        .ok_or_else(|| format!("expected #rrggbb color, got {raw:?}"))?;
    if hex_str.len() != 6 {
        return Err(format!("expected 6-digit hex color, got {raw:?}"));
    }
    let val = u32::from_str_radix(hex_str, 16).map_err(|_| format!("invalid hex color {raw:?}"))?;
    Ok(rgb(val).into())
}

fn parse_ctx_item(p: &Props) -> Result<ContextItem, String> {
    if let Some(unknown) = p.keys().find(|k| !CTX_ITEM_PROPS.contains(k)) {
        return Err(format!(
            "unknown live-session context item prop {unknown:?}"
        ));
    }
    let id = p.str("id").ok_or("context item.id must be a string")?;
    let label = p
        .str("label")
        .ok_or("context item.label must be a string")?;
    let tokens = p
        .i64("tokens")
        .ok_or("context item.tokens must be an integer")?
        .max(0) as u64;
    Ok(ContextItem::new(id.to_owned(), label.to_owned(), tokens))
}

fn parse_part(p: &Props) -> Result<ContextPart, String> {
    if let Some(unknown) = p.keys().find(|k| !PART_PROPS.contains(k)) {
        return Err(format!(
            "unknown live-session context part prop {unknown:?}"
        ));
    }
    let id = p.str("id").ok_or("context part.id must be a string")?;
    let label = p
        .str("label")
        .ok_or("context part.label must be a string")?;
    let tokens = p.i64("tokens").unwrap_or(0).max(0) as u64;
    let mut part = ContextPart::new(id.to_owned(), label.to_owned(), tokens);

    if let Some(items) = p.objects("items") {
        let parsed = items
            .iter()
            .map(parse_ctx_item)
            .collect::<Result<Vec<_>, _>>()?;
        part = part.items(parsed);
    }
    if p.bool("locked") {
        part = part.locked(true);
    }
    if let Some(share) = p.f32("compact") {
        part = part.compact_share(share);
    } else if p.bool("compact") {
        part = part.compact(true);
    }
    if let Some(color) = p.str("color") {
        part = part.color(parse_hex_color(color)?);
    }
    Ok(part)
}

fn parse_context(p: &Props) -> Result<SessionContext, String> {
    if let Some(unknown) = p.keys().find(|k| !CONTEXT_PROPS.contains(k)) {
        return Err(format!("unknown live-session context prop {unknown:?}"));
    }
    let limit = p
        .i64("limit")
        .ok_or("context.limit must be an integer")?
        .max(0) as u64;
    let raw_parts = p.objects("parts").ok_or("context.parts must be an array")?;
    let parts = raw_parts
        .iter()
        .map(parse_part)
        .collect::<Result<Vec<_>, _>>()?;
    let mut ctx = SessionContext::new(limit, parts);
    if let Some(model) = p.str("model") {
        ctx = ctx.model(model.to_owned());
    }
    if let Some(icon) = p.str("modelIcon") {
        let parsed = match icon {
            "claude" => ContextModelIcon::Claude,
            "openai" => ContextModelIcon::OpenAi,
            "gemini" => ContextModelIcon::Gemini,
            other => return Err(format!("unknown live-session context.modelIcon {other:?}")),
        };
        ctx = ctx.model_icon(parsed);
    }
    Ok(ctx)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown live-session prop {unknown:?}"));
    }

    let task = props.str("task").ok_or("task must be a string")?;
    let status = match props.str("status").unwrap_or("running") {
        "running" => AgentSteeringStatus::Running,
        "paused" => AgentSteeringStatus::Paused,
        "done" => AgentSteeringStatus::Done,
        other => return Err(format!("unknown live-session status {other:?}")),
    };

    let agents = props
        .objects("agents")
        .map(|arr| arr.iter().map(parse_agent).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let messages = props
        .objects("messages")
        .map(|arr| arr.iter().map(parse_message).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let steps = props
        .objects("steps")
        .map(|arr| arr.iter().map(parse_step).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut el = LiveSession::new(
        format!("story-lss-{id}"),
        task.to_owned(),
        agents,
        messages,
        steps,
    )
    .status(status)
    .live(props.bool("live"))
    .pin(LiveSessionPin {
        freeze: pin.freeze,
        ..Default::default()
    });

    if let Some(ms) = props
        .i64("elapsedMs")
        .or_else(|| props.i64("startedOffsetMs"))
    {
        el = el.elapsed_ms(ms.max(0) as u64);
    }
    if let Some(ctx) = props.object("context") {
        el = el.context(parse_context(&ctx)?);
    }
    if let Some(logo_names) = props.strings("logos") {
        let mut parsed = Vec::with_capacity(logo_names.len());
        for name in logo_names {
            let brand = StreamBrandLogo::from_name(name)
                .ok_or_else(|| format!("unknown live-session logo {name:?}"))?;
            parsed.push((name.to_owned(), brand));
        }
        el = el.logos(parsed);
    }
    if let Some(fa) = props.str("focusAgent") {
        el = el.focus_agent(Some(fa.to_owned().into()));
    }
    if props.bool("composer") {
        el = el.on_send(|_, _, _| {});
    }
    if props.bool("canPause") {
        el = el.on_pause(|_, _| {});
    }
    if props.bool("canResume") {
        el = el.on_resume(|_, _| {});
    }
    if let Some(h) = props.f32("maxHeight") {
        el = el.max_height(px(h));
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }

    Ok(el.into_any_element())
}

struct LiveSessionDemoView {
    status: AgentSteeringStatus,
    agents: Vec<StreamAgent>,
    messages: Vec<StreamMessage>,
    steps: Vec<SessionStep>,
    context: SessionContext,
    next_id: usize,
    log: String,
}

impl Render for LiveSessionDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_focus = cx.entity().clone();
        let this_send = cx.entity().clone();
        let this_pause = cx.entity().clone();
        let this_resume = cx.entity().clone();

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                LiveSession::new(
                    "live-session-demo",
                    "Ship Q3 pricing page refresh",
                    self.agents.clone(),
                    self.messages.clone(),
                    self.steps.clone(),
                )
                .status(self.status)
                .elapsed_ms(134_000)
                .live(self.status == AgentSteeringStatus::Running)
                .context(self.context.clone())
                .logos([
                    ("Notion", StreamBrandLogo::Notion),
                    ("Figma", StreamBrandLogo::Figma),
                    ("Stripe", StreamBrandLogo::Stripe),
                    ("GitHub", StreamBrandLogo::GitHub),
                ])
                .on_focus_agent_change(move |agent, _, cx| {
                    let label = agent.unwrap_or("Everyone").to_owned();
                    this_focus.update(cx, |v, cx| {
                        v.log = format!("Focused: {label}");
                        cx.notify();
                    });
                })
                .on_send(move |draft, _, cx| {
                    let draft_c = draft.clone();
                    this_send.update(cx, |v, cx| {
                        v.next_id += 1;
                        let id: SharedString = format!("u{}", v.next_id).into();
                        let mut msg = StreamMessage::new(
                            id,
                            "you",
                            draft_c.to.clone(),
                            if draft_c.reply_to.is_some() {
                                StreamMessageKind::Reply
                            } else {
                                StreamMessageKind::Ask
                            },
                            draft_c.text.clone(),
                        )
                        .at("now");
                        if let Some(r) = draft_c.reply_to {
                            msg = msg.reply_to(r);
                        }
                        v.messages.push(msg);
                        v.log = format!("Sent: \"{}\"", draft_c.text);
                        cx.notify();
                    });
                })
                .on_pause(move |_, cx| {
                    this_pause.update(cx, |v, cx| {
                        v.status = AgentSteeringStatus::Paused;
                        v.log = "Session paused".into();
                        cx.notify();
                    });
                })
                .on_resume(move |_, cx| {
                    this_resume.update(cx, |v, cx| {
                        v.status = AgentSteeringStatus::Running;
                        v.log = "Session resumed".into();
                        cx.notify();
                    });
                }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.log.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    AnyView::from(cx.new(|_| LiveSessionDemoView {
        status: AgentSteeringStatus::Running,
        agents: vec![
            StreamAgent::new("researcher", "Researcher").model("claude-sonnet-4"),
            StreamAgent::new("designer", "Designer").model("gpt-4.1"),
            StreamAgent::new("engineer", "Engineer").model("claude-sonnet-4"),
        ],
        messages: vec![
            StreamMessage::new(
                "m1",
                "researcher",
                ["designer"],
                StreamMessageKind::Handoff,
                "Pulled Q3 tier benchmarks from Notion and attached the conversion table.",
            )
            .at("10:02")
            .attachments([StreamAttachment::new("conversion.csv")
                .preview("tier,trial_to_paid\npro,14.2%\nscale,21.8%")
                .meta("2 rows")]),
            StreamMessage::new(
                "m2",
                "designer",
                ["engineer"],
                StreamMessageKind::Share,
                "Updated Figma hero frames and aligned the Stripe checkout badges.",
            )
            .at("10:05"),
            StreamMessage::new(
                "m3",
                "engineer",
                ["all"],
                StreamMessageKind::Reply,
                "Verified plan lookup latency locally and opened PR on GitHub.",
            )
            .reply_to("m1")
            .at("10:08"),
            StreamMessage::new(
                "m4",
                "designer",
                ["you"],
                StreamMessageKind::Question,
                "Should we show per-seat breakdown on the Starter card?",
            )
            .at("10:11"),
        ],
        steps: vec![
            SessionStep::new("s1", "Audit existing Q3 pricing tiers")
                .agent("researcher")
                .done()
                .duration_ms(28_400),
            SessionStep::new("s2", "Refresh tier cards and checkout badges")
                .agent("designer")
                .done()
                .duration_ms(41_200),
            SessionStep::new("s3", "Implement tier table and coupon guardrails")
                .agent("engineer")
                .active()
                .elapsed_ms(19_600)
                .note(
                    SteerNote::new("n1", "Keep legacy annual coupons valid through Friday")
                        .picked(SteerPicked::Now),
                ),
            SessionStep::new("s4", "Approve Starter card copy")
                .agent("you")
                .pending(),
            SessionStep::new("s5", "Deploy preview and run smoke checks")
                .agent("engineer")
                .pending(),
        ],
        context: SessionContext::new(
            200_000,
            vec![
                ContextPart::new("system", "System", 4_800).locked(true),
                ContextPart::new("tools", "Tools", 22_400),
                ContextPart::with_items(
                    "files",
                    "Files",
                    vec![
                        ContextItem::new("f1", "src/pricing/tiers.ts", 12_600),
                        ContextItem::new("f2", "docs/q3-brief.md", 8_400),
                    ],
                ),
                ContextPart::new("conv", "Conversation", 46_200).compact(true),
            ],
        )
        .model("claude-opus-4-6")
        .model_icon(ContextModelIcon::Claude),
        next_id: 0,
        log: "Click an agent tab to filter the stream and highlight their steps in Team plan, send a message, or pause/resume."
            .into(),
    }))
}

pub const DEMO: Option<DemoFn> = Some(demo);
