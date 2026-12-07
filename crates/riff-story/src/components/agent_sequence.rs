use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::agent_sequence::{
    AgentSequence, AgentSequencePin, SeqLogo, SeqMessage, SeqMessageKind, SeqMessageStatus,
    SeqParticipant, SeqParticipantKind,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "title",
    "participants",
    "messages",
    "running",
    "times",
    "width",
];
const PARTICIPANT_PROPS: &[&str] = &["id", "name", "kind", "logo", "model", "description"];
const MESSAGE_PROPS: &[&str] = &[
    "id", "from", "to", "label", "kind", "reply_to", "status", "at", "frame", "detail",
];

fn parse_participant(p: &Props) -> Result<SeqParticipant, String> {
    if let Some(unknown) = p.keys().find(|k| !PARTICIPANT_PROPS.contains(k)) {
        return Err(format!("unknown participant prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("participant.id must be a string")?;
    let name = p.str("name").ok_or("participant.name must be a string")?;
    let kind = match p.str("kind").unwrap_or("agent") {
        "person" => SeqParticipantKind::Person,
        "agent" => SeqParticipantKind::Agent,
        "tool" => SeqParticipantKind::Tool,
        other => return Err(format!("unknown participant.kind {other:?}")),
    };
    let mut part = SeqParticipant::new(id.to_owned(), name.to_owned()).kind(kind);
    if let Some(logo_name) = p.str("logo") {
        let logo = SeqLogo::from_name(logo_name)
            .ok_or_else(|| format!("unknown participant.logo {logo_name:?}"))?;
        part = part.logo(logo);
    }
    if let Some(model) = p.str("model") {
        part = part.model(model.to_owned());
    }
    if let Some(desc) = p.str("description") {
        part = part.description(desc.to_owned());
    }
    Ok(part)
}

fn parse_message(p: &Props) -> Result<SeqMessage, String> {
    if let Some(unknown) = p.keys().find(|k| !MESSAGE_PROPS.contains(k)) {
        return Err(format!("unknown message prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("message.id must be a string")?;
    let from = p.str("from").ok_or("message.from must be a string")?;
    let to = p.str("to").ok_or("message.to must be a string")?;
    let label = p.str("label").ok_or("message.label must be a string")?;
    let kind = match p.str("kind").unwrap_or("call") {
        "call" => SeqMessageKind::Call,
        "reply" => SeqMessageKind::Reply,
        other => return Err(format!("unknown message.kind {other:?}")),
    };

    let mut msg = SeqMessage::new(
        id.to_owned(),
        from.to_owned(),
        to.to_owned(),
        label.to_owned(),
    )
    .kind(kind);
    if let Some(rt) = p.str("reply_to") {
        msg = msg.reply_to(rt.to_owned());
    }
    if let Some(st) = p.str("status") {
        let parsed = match st {
            "failed" => SeqMessageStatus::Failed,
            "waiting" => SeqMessageStatus::Waiting,
            other => return Err(format!("unknown message.status {other:?}")),
        };
        msg = msg.status(parsed);
    }
    if let Some(at) = p.i64("at") {
        msg = msg.at(at.max(0) as u64);
    }
    if let Some(frame) = p.str("frame") {
        msg = msg.frame(frame.to_owned());
    }
    if let Some(detail) = p.str("detail") {
        msg = msg.detail(detail.to_owned());
    }
    Ok(msg)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown agent-sequence prop {unknown:?}"));
    }

    let participants = props
        .objects("participants")
        .map(|arr| {
            arr.iter()
                .map(parse_participant)
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?
        .unwrap_or_default();

    let messages = props
        .objects("messages")
        .map(|arr| arr.iter().map(parse_message).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut el = AgentSequence::new(format!("story-asq-{id}"), participants, messages)
        .running(props.bool_or("running", true))
        .pin(AgentSequencePin {
            freeze: pin.freeze,
            ..Default::default()
        });

    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if props.keys().any(|k| k == "times") {
        el = el.times(props.bool("times"));
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }

    Ok(el.into_any_element())
}

struct AgentSequenceDemoView {
    log: String,
}

impl Render for AgentSequenceDemoView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_sel = cx.entity().clone();

        let participants = vec![
            SeqParticipant::new("you", "You")
                .person()
                .description("Initiated the webhook migration run."),
            SeqParticipant::new("lead", "Lead")
                .agent()
                .model("claude-opus-4")
                .description("Coordinates planning, retries, and PR handoff."),
            SeqParticipant::new("researcher", "Researcher")
                .agent()
                .model("claude-sonnet-4"),
            SeqParticipant::new("coder", "Coder")
                .agent()
                .model("claude-sonnet-4"),
            SeqParticipant::new("github", "GitHub")
                .tool()
                .logo(SeqLogo::GitHub),
        ];

        let messages = vec![
            SeqMessage::new("m1", "you", "lead", "Migrate Stripe webhooks").at(0),
            SeqMessage::new("m2", "lead", "lead", "Draft rollout plan").at(1_200),
            SeqMessage::new("m3", "lead", "researcher", "Audit webhook handlers")
                .frame("par")
                .at(2_400),
            SeqMessage::new("m4", "lead", "github", "List open PRs")
                .frame("par")
                .at(2_600),
            SeqMessage::new("m5", "github", "lead", "3 open PRs")
                .reply()
                .reply_to("m4")
                .frame("par")
                .at(4_100),
            SeqMessage::new("m6", "researcher", "lead", "4 handlers mapped")
                .reply()
                .reply_to("m3")
                .frame("par")
                .at(6_800),
            SeqMessage::new("m7", "lead", "coder", "Patch signature check")
                .frame("retry")
                .at(8_200),
            SeqMessage::new("m8", "coder", "lead", "Replay fixture failed")
                .reply()
                .reply_to("m7")
                .failed()
                .frame("retry")
                .detail("AssertionError: missing legacy HMAC fallback header")
                .at(14_900),
            SeqMessage::new("m9", "lead", "coder", "Keep v1 header fallback")
                .frame("retry")
                .at(16_500),
            SeqMessage::new("m10", "lead", "you", "PR #214 ready for review")
                .reply()
                .reply_to("m1")
                .at(24_800),
        ];

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                AgentSequence::new("agent-sequence-demo", participants, messages)
                    .title("Ship webhook migration")
                    .running(false)
                    .w(px(760.))
                    .on_select(move |msg, _, cx| {
                        let text = match msg {
                            Some(m) => format!("Selected message {}: {}", m.id, m.label),
                            None => "Cleared selection".into(),
                        };
                        this_sel.update(cx, |v, cx| {
                            v.log = text;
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
    cx.new(|_| AgentSequenceDemoView {
        log: "Click any participant pill or message arrow, or use Up/Down/Enter/Esc.".into(),
    })
    .into()
}

pub const DEMO: Option<DemoFn> = Some(demo);
