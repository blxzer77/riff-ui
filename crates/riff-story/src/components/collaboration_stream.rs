use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use riff_ui::collaboration_stream::{
    CollaborationStream, CollaborationStreamPin, StreamAgent, StreamAttachment,
    StreamAttachmentKind, StreamBrandLogo, StreamDetailItem, StreamDetails, StreamFact, StreamIcon,
    StreamMessage, StreamMessageKind,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "agents",
    "messages",
    "live",
    "maxHeight",
    "logos",
    "selected",
    "focusAgent",
    "composer",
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
const ITEM_PROPS: &[&str] = &["label", "detail", "icon"];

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
        other => Err(format!(
            "unknown collaboration-stream message kind {other:?}"
        )),
    }
}

fn parse_att_kind(s: &str) -> Result<StreamAttachmentKind, String> {
    match s {
        "file" => Ok(StreamAttachmentKind::File),
        "folder" => Ok(StreamAttachmentKind::Folder),
        "table" => Ok(StreamAttachmentKind::Table),
        "tool" => Ok(StreamAttachmentKind::Tool),
        "link" => Ok(StreamAttachmentKind::Link),
        other => Err(format!(
            "unknown collaboration-stream attachment kind {other:?}"
        )),
    }
}

fn parse_agent(p: &Props) -> Result<StreamAgent, String> {
    if let Some(unknown) = p.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown agent prop {unknown:?}"));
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
        return Err(format!("unknown attachment prop {unknown:?}"));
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
        return Err(format!("unknown details prop {unknown:?}"));
    }
    let mut out = StreamDetails::new();
    if let Some(facts) = p.objects("facts") {
        let mut parsed = Vec::with_capacity(facts.len());
        for f in &facts {
            if let Some(unknown) = f.keys().find(|k| !FACT_PROPS.contains(k)) {
                return Err(format!("unknown fact prop {unknown:?}"));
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
            if let Some(unknown) = it.keys().find(|k| !ITEM_PROPS.contains(k)) {
                return Err(format!("unknown detail item prop {unknown:?}"));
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
        return Err(format!("unknown message prop {unknown:?}"));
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

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown collaboration-stream prop {unknown:?}"));
    }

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

    let mut el = CollaborationStream::new(format!("story-crs-{id}"), agents, messages)
        .live(props.bool("live"))
        .pin(CollaborationStreamPin {
            freeze: pin.freeze,
            ..Default::default()
        });

    if let Some(h) = props.f32("maxHeight") {
        el = el.max_height(px(h));
    }
    if let Some(logo_names) = props.strings("logos") {
        let mut parsed = Vec::with_capacity(logo_names.len());
        for name in logo_names {
            let brand = StreamBrandLogo::from_name(name)
                .ok_or_else(|| format!("unknown collaboration-stream logo {name:?}"))?;
            parsed.push((name.to_owned(), brand));
        }
        el = el.logos(parsed);
    }
    if let Some(sel) = props.str("selected") {
        el = el.selected(Some(sel.to_owned().into()));
    }
    if let Some(fa) = props.str("focusAgent") {
        el = el.focus_agent(Some(fa.to_owned().into()));
    }
    if props.bool("composer") {
        el = el.on_send(|_, _, _| {});
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }

    Ok(el.into_any_element())
}

struct StreamDemoView {
    agents: Vec<StreamAgent>,
    messages: Vec<StreamMessage>,
    next_id: usize,
    log: String,
}

impl Render for StreamDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_send = cx.entity().clone();

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                CollaborationStream::new(
                    "collaboration-stream-demo",
                    self.agents.clone(),
                    self.messages.clone(),
                )
                .w(px(640.))
                .live(true)
                .max_height(px(420.))
                .logos([
                    ("Notion", StreamBrandLogo::Notion),
                    ("Figma", StreamBrandLogo::Figma),
                    ("Stripe", StreamBrandLogo::Stripe),
                    ("GitHub", StreamBrandLogo::GitHub),
                ])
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
    AnyView::from(cx.new(|_| StreamDemoView {
        agents: vec![
            StreamAgent::new("researcher", "Researcher").model("claude-sonnet-4"),
            StreamAgent::new("designer", "Designer").model("gpt-4.1"),
            StreamAgent::new("engineer", "Engineer").model("claude-sonnet-4"),
        ],
        messages: vec![
            StreamMessage::new(
                "m0",
                "researcher",
                ["designer"],
                StreamMessageKind::Spawn,
                "",
            ),
            StreamMessage::new(
                "m1",
                "researcher",
                ["designer"],
                StreamMessageKind::Handoff,
                "Pulled checkout latency notes from Notion and attached benchmarks.",
            )
            .at("10:02")
            .attachments([
                StreamAttachment::new("benchmarks.csv")
                    .preview("endpoint,p50_ms,p99_ms\ncheckout,14,42\nwebhook,9,19")
                    .meta("2 rows"),
                StreamAttachment::new("specs/checkout/")
                    .preview("README.md\nretry-flow.md\ntokens/\n  colors.json")
                    .meta("4 files"),
            ]),
            StreamMessage::new(
                "m2",
                "designer",
                ["engineer"],
                StreamMessageKind::Share,
                "Updated Figma frames and verified Stripe badge alignment.",
            )
            .at("10:05")
            .attachments([StreamAttachment::new("retry-banner.md")
                .preview("# Retry banner\n\nKeep compact spacing under 380px.\n\n- Use tabular numbers for elapsed clock")
                .meta("1.2 KB")])
            .details(
                StreamDetails::new()
                    .facts([
                        StreamFact::new("Tokens", "2.4k"),
                        StreamFact::new("Took", "8.2s"),
                        StreamFact::new("Cost", "$0.018"),
                    ])
                    .items([
                        StreamDetailItem::new("Read Figma tokens")
                            .detail("14 vars")
                            .icon(StreamIcon::Brand(StreamBrandLogo::Figma)),
                        StreamDetailItem::new("Checked Stripe webhook UI")
                            .detail("2 frames")
                            .icon(StreamIcon::Brand(StreamBrandLogo::Stripe)),
                    ]),
            ),
            StreamMessage::new(
                "m3",
                "engineer",
                ["all"],
                StreamMessageKind::Reply,
                "Benchmarks confirmed locally and pushed PR to GitHub.",
            )
            .reply_to("m1")
            .at("10:09"),
            StreamMessage::new(
                "m4",
                "designer",
                ["you"],
                StreamMessageKind::Question,
                "Should we expose the 90-day retention toggle on the self-serve plan?",
            )
            .at("10:11"),
        ],
        next_id: 0,
        log: "Filter tabs, click messages for details, click attachments to preview, click Reply or @ to mention, and press Enter to send.".into(),
    }))
}

pub const DEMO: Option<DemoFn> = Some(demo);
