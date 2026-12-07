use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::fallback_chain::{
    FallbackAttempt, FallbackChain, FallbackChainPin, FallbackDetail, FallbackStatus,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const FIXED_NOW: u64 = 1_700_000_000_000;

const PROPS: &[&str] = &["width", "title", "route", "attempts", "with_retry"];

fn parse_status(s: &str) -> Result<FallbackStatus, String> {
    match s {
        "waiting" => Ok(FallbackStatus::Waiting),
        "trying" => Ok(FallbackStatus::Trying),
        "failed" => Ok(FallbackStatus::Failed),
        "answered" => Ok(FallbackStatus::Answered),
        "skipped" => Ok(FallbackStatus::Skipped),
        other => Err(format!("unknown attempt status {other:?}")),
    }
}

fn parse_attempt(p: &Props) -> Result<FallbackAttempt, String> {
    const KEYS: &[&str] = &[
        "id",
        "model",
        "provider",
        "region",
        "status",
        "started_ago_ms",
        "duration",
        "timeout",
        "cost",
        "reason",
        "note",
        "details",
    ];
    if let Some(unknown) = p.keys().find(|k| !KEYS.contains(k)) {
        return Err(format!("unknown attempt prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("attempt.id must be a string")?;
    let model = p.str("model").ok_or("attempt.model must be a string")?;
    let status = parse_status(p.str("status").ok_or("attempt.status must be a string")?)?;

    let mut a = FallbackAttempt::new(id.to_owned(), model.to_owned(), status);
    if let Some(prov) = p.str("provider") {
        a = a.provider(prov.to_owned());
    }
    if let Some(reg) = p.str("region") {
        a = a.region(reg.to_owned());
    }
    if let Some(ago) = p.i64("started_ago_ms") {
        a = a.started_at(FIXED_NOW.saturating_sub(ago.max(0) as u64));
    }
    if let Some(dur) = p.i64("duration") {
        a = a.duration(dur.max(0) as u64);
    }
    if let Some(to) = p.i64("timeout") {
        a = a.timeout(to.max(0) as u64);
    }
    if let Some(cost) = p.f32("cost") {
        a = a.cost(f64::from(cost));
    }
    if let Some(reason) = p.str("reason") {
        a = a.reason(reason.to_owned());
    }
    if let Some(note) = p.str("note") {
        a = a.note(note.to_owned());
    }
    if let Some(dets) = p.objects("details") {
        let mut parsed = Vec::with_capacity(dets.len());
        for d in dets {
            let label = d.str("label").ok_or("detail.label must be a string")?;
            let value = d.str("value").ok_or("detail.value must be a string")?;
            parsed.push(FallbackDetail::new(label.to_owned(), value.to_owned()));
        }
        a = a.details(parsed);
    }
    Ok(a)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let attempts = props
        .objects("attempts")
        .map(|arr| arr.iter().map(parse_attempt).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut chain = FallbackChain::new(format!("story-fbk-{id}"), attempts)
        .now(FIXED_NOW)
        .pin(FallbackChainPin {
            freeze: pin.freeze,
            hovered: None,
        });

    if let Some(title) = props.str("title") {
        chain = chain.title(title.to_owned());
    }
    if let Some(route) = props.str("route") {
        chain = chain.route(route.to_owned());
    }
    if props.bool("with_retry") {
        chain = chain.on_retry(|_, _| {});
    }
    if let Some(w) = props.f32("width") {
        chain = chain.w(px(w));
    }

    Ok(chain.into_any_element())
}

struct Demo {
    retries: usize,
}

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let answered = self.retries.is_multiple_of(2);
        let entity = cx.entity().clone();
        let attempts = if answered {
            vec![
                FallbackAttempt::new("claude", "Claude Sonnet 4.5", FallbackStatus::Failed)
                    .provider("Anthropic")
                    .region("us-east-1")
                    .duration(3200)
                    .timeout(10_000)
                    .cost(0.0)
                    .reason("Rate limit (429)"),
                FallbackAttempt::new("gpt", "GPT-5", FallbackStatus::Answered)
                    .provider("OpenAI")
                    .region("us-west-2")
                    .duration(1840)
                    .timeout(10_000)
                    .cost(0.0042)
                    .note("218 tokens"),
                FallbackAttempt::new("gemini", "Gemini 3 Flash", FallbackStatus::Skipped)
                    .provider("Google")
                    .timeout(10_000),
            ]
        } else {
            vec![
                FallbackAttempt::new("claude", "Claude Sonnet 4.5", FallbackStatus::Failed)
                    .provider("Anthropic")
                    .duration(4100)
                    .timeout(10_000)
                    .reason("Overloaded (529)"),
                FallbackAttempt::new("gpt", "GPT-5", FallbackStatus::Failed)
                    .provider("OpenAI")
                    .duration(10_000)
                    .timeout(10_000)
                    .reason("Timed out"),
            ]
        };

        div().p(px(24.)).child(
            FallbackChain::new("fallback-chain-demo", attempts)
                .title("Support reply")
                .route("/v1/chat")
                .now(FIXED_NOW)
                .on_retry(move |_, cx| {
                    entity.update(cx, |this, cx| {
                        this.retries += 1;
                        cx.notify();
                    });
                }),
        )
    }
}

pub const DEMO: Option<DemoFn> =
    Some(|_, cx: &mut App| AnyView::from(cx.new(|_| Demo { retries: 0 })));
