use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::comments_panel::{
    CommentAuthor, CommentsFilter, CommentsPanel, CommentsPanelPin, EditRunStatus, PanelComment,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const FIXED_NOW_MS: i64 = 1_700_000_000_000;

const PROPS: &[&str] = &[
    "title",
    "width",
    "closable",
    "current_user",
    "comments",
    "pin_filter",
    "pin_sort_open",
    "pin_resolved",
    "pin_edit_done",
    "pin_draft",
];

fn parse_comment(p: &Props) -> Result<PanelComment, String> {
    let id = p.str("id").ok_or("comment.id must be a string")?;
    let author = p.str("author").ok_or("comment.author must be a string")?;
    let age_mins = p.i64("age_mins").unwrap_or(0);
    let text = p.str("text").ok_or("comment.text must be a string")?;
    Ok(PanelComment::new(
        id.to_owned(),
        CommentAuthor::new(author.to_owned()),
        FIXED_NOW_MS - age_mins * 60_000,
        text.to_owned(),
    ))
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let comments = props
        .objects("comments")
        .map(|arr| arr.iter().map(parse_comment).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let current_user = CommentAuthor::new(
        props
            .str("current_user")
            .unwrap_or("Noah Keller")
            .to_owned(),
    );

    let mut cp_pin = CommentsPanelPin {
        now_ms: Some(FIXED_NOW_MS),
        freeze: pin.freeze,
        ..Default::default()
    };

    if let Some(f) = props.str("pin_filter") {
        cp_pin.filter = Some(match f {
            "all" => CommentsFilter::All,
            "questions" => CommentsFilter::Questions,
            "edits" => CommentsFilter::Edits,
            other => return Err(format!("unknown pin_filter {other:?}")),
        });
    }
    if props.keys().any(|k| k == "pin_sort_open") {
        cp_pin.sort_open = Some(props.bool("pin_sort_open"));
    }
    if let Some(resolved) = props.strings("pin_resolved") {
        cp_pin.resolved_ids = resolved.into_iter().map(|s| s.to_owned().into()).collect();
    }
    if let Some(done) = props.strings("pin_edit_done") {
        for cid in done {
            cp_pin
                .edit_states
                .insert(cid.to_owned().into(), EditRunStatus::Done);
        }
    }
    if let Some(draft) = props.str("pin_draft") {
        cp_pin.draft = Some(draft.to_owned().into());
    }

    let mut el = CommentsPanel::new(format!("story-cp-{id}"), comments, current_user).pin(cp_pin);
    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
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
        div().p(px(24.)).child(
            CommentsPanel::new(
                "comments-panel-demo",
                vec![
                    PanelComment::new(
                        "1",
                        CommentAuthor::new("Mara Lindqvist"),
                        now - 2 * 60_000,
                        "/edit Rename every “customers” to “members” on the pricing page.",
                    ),
                    PanelComment::new(
                        "2",
                        CommentAuthor::new("Jonas Weber"),
                        now - 5 * 60_000,
                        "Should we mention the launch discount in the hero too?",
                    ),
                    PanelComment::new(
                        "3",
                        CommentAuthor::new("Lena Hart"),
                        now - 11 * 60_000,
                        "The new illustrations look great on mobile.",
                    ),
                    PanelComment::new(
                        "4",
                        CommentAuthor::new("Theo Brandt"),
                        now - 18 * 60_000,
                        "/edit Shorten every FAQ answer to two sentences.",
                    ),
                ],
                CommentAuthor::new("Noah Keller"),
            )
            .on_close(|_, _| {}),
        )
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx: &mut App| AnyView::from(cx.new(|_| Demo)));
