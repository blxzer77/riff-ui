use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::comment_thread::{CommentThread, CommentThreadPin, ThreadAuthor, ThreadMessage};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const FIXED_NOW_MS: i64 = 1_700_000_000_000;

const PROPS: &[&str] = &[
    "title",
    "width",
    "closable",
    "current_user",
    "assistant_name",
    "messages",
    "pin_open",
    "pin_draft",
    "pin_thinking",
];

fn parse_message(p: &Props) -> Result<ThreadMessage, String> {
    let id = p.str("id").ok_or("message.id must be a string")?;
    let author_name = p.str("author").ok_or("message.author must be a string")?;
    let is_assistant = p.bool("assistant");
    let author = if is_assistant {
        ThreadAuthor::assistant_default(author_name.to_owned())
    } else {
        ThreadAuthor::new(author_name.to_owned())
    };
    let age_mins = p.i64("age_mins").unwrap_or(0);
    let text = p.str("text").ok_or("message.text must be a string")?;
    let mut msg = ThreadMessage::new(
        id.to_owned(),
        author,
        FIXED_NOW_MS - age_mins * 60_000,
        text.to_owned(),
    );
    if let Some(status) = p.str("status") {
        msg = msg.status(status.to_owned());
    }
    if let Some(details) = p.strings("details") {
        msg = msg.details(details.into_iter().map(str::to_owned));
    }
    Ok(msg)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let mut messages = props
        .objects("messages")
        .map(|arr| arr.iter().map(parse_message).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let current_user = ThreadAuthor::new(
        props
            .str("current_user")
            .unwrap_or("Noah Keller")
            .to_owned(),
    );

    let mut ct_pin = CommentThreadPin {
        now_ms: Some(FIXED_NOW_MS),
        freeze: pin.freeze,
        ..Default::default()
    };

    if let Some(open_ids) = props.strings("pin_open") {
        ct_pin.open_ids = open_ids.into_iter().map(|s| s.to_owned().into()).collect();
    }
    if let Some(draft) = props.str("pin_draft") {
        ct_pin.draft = Some(draft.to_owned().into());
    }
    if props.bool("pin_thinking") {
        // Match React adapter submitting "@Atlas check tone" just now to enter thinking state
        messages.push(ThreadMessage::new(
            "m-pending",
            current_user.clone(),
            FIXED_NOW_MS,
            "@Atlas check tone",
        ));
        ct_pin.thinking = Some(true);
    }

    let mut el = CommentThread::new(format!("story-ct-{id}"), messages, current_user).pin(ct_pin);
    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(aname) = props.str("assistant_name") {
        el = el.assistant(ThreadAuthor::assistant_default(aname.to_owned()));
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }
    if props.bool("closable") {
        el = el.on_close(|_, _| {});
    }

    Ok(el.into_any_element())
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(FIXED_NOW_MS);
        let atlas = ThreadAuthor::assistant_default("Atlas");
        let atlas_reply = atlas.clone();
        div().p(px(24.)).child(
            CommentThread::new(
                "comment-thread-demo",
                vec![
                    ThreadMessage::new(
                        "1",
                        ThreadAuthor::new("Mara Lindqvist"),
                        now - 4 * 60_000,
                        "/edit Rename every “customers” to “members” on the pricing page.",
                    ),
                    ThreadMessage::new(
                        "2",
                        atlas.clone(),
                        now - 3 * 60_000,
                        "Done — replaced all 6 occurrences across the hero and tier cards.",
                    )
                    .status("Updated 4 blocks")
                    .details([
                        "Pricing hero subtitle",
                        "Starter & Pro tier cards",
                        "Annual billing FAQ",
                    ]),
                ],
                ThreadAuthor::new("Noah Keller"),
            )
            .assistant(atlas)
            .on_close(|_, _| {})
            .on_reply(move |text, _, _| {
                if text.contains("@Atlas") {
                    Some(
                        ThreadMessage::new(
                            "reply-atlas",
                            atlas_reply.clone(),
                            now,
                            "Updated the footer copy to match the new member wording.",
                        )
                        .status("Updated 1 block")
                        .details(["Footer pricing link"]),
                    )
                } else {
                    None
                }
            }),
        )
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx: &mut App| AnyView::from(cx.new(|_| Demo)));
