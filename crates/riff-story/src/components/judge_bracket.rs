use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::judge_bracket::{BracketContender, BracketMatch, ContenderIcon, JudgeBracket};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

const PROPS: &[&str] = &["variant", "width"];

fn four_contenders() -> Vec<BracketContender> {
    vec![
        BracketContender::new("claude", "Claude Opus")
            .icon(ContenderIcon::Claude)
            .meta("$0.014 · 1.6s")
            .output("Wraps fetch with full-jitter exponential backoff and preserves AbortError."),
        BracketContender::new("gpt", "GPT-5")
            .icon(ContenderIcon::OpenAi)
            .meta("$0.011 · 1.2s")
            .output("Retries 5xx and 429 responses up to 3 times using Retry-After when present."),
        BracketContender::new("grok", "Grok 3")
            .icon(ContenderIcon::Grok)
            .meta("$0.009 · 1.1s")
            .output("Combines a lightweight circuit breaker with bounded backoff per host."),
        BracketContender::new("gemini", "Gemini Pro")
            .icon(ContenderIcon::Gemini)
            .meta("$0.007 · 0.9s")
            .output("Uses AbortSignal.timeout with two fast retries on transient network faults."),
    ]
}

fn settled_matches() -> Vec<BracketMatch> {
    vec![
        BracketMatch::new(0, 0)
            .winner("claude")
            .scores(9.4, 8.7)
            .reason(
                "Claude Opus preserves AbortError and avoids thundering herds with full jitter.",
            ),
        BracketMatch::new(0, 1)
            .winner("grok")
            .scores(8.9, 8.2)
            .reason("Grok 3 prevents cascading overload with its per-host breaker."),
        BracketMatch::new(1, 0)
            .winner("claude")
            .scores(9.5, 8.8)
            .reason("Cleaner edge-case handling, concise API, and zero extra state to manage."),
    ]
}

fn judging_matches() -> Vec<BracketMatch> {
    vec![
        BracketMatch::new(0, 0)
            .winner("claude")
            .scores(9.4, 8.7)
            .reason(
                "Claude Opus preserves AbortError and avoids thundering herds with full jitter.",
            ),
        BracketMatch::new(0, 1).judging(true),
    ]
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown judge-bracket prop: {unknown}"));
    }

    let width = props.f32("width").unwrap_or(580.0);
    let variant = props.str("variant").unwrap_or("settled");

    let mut bracket = match variant {
        "settled" | "narrow" => {
            JudgeBracket::new(id.to_owned(), four_contenders(), settled_matches())
                .task("Retry helper with jitter")
                .judge("Sonnet 4.5")
                .w(px(width))
                .on_pick(|_, _, _| {})
        }
        "judging" => JudgeBracket::new(id.to_owned(), four_contenders(), judging_matches())
            .task("Retry helper with jitter")
            .judge("Sonnet 4.5")
            .w(px(width)),
        "final-only" => JudgeBracket::new(
            id.to_owned(),
            four_contenders().into_iter().take(2),
            vec![
                BracketMatch::new(0, 0)
                    .winner("claude")
                    .scores(9.2, 8.5)
                    .reason("More specific impact framing and clearer upgrade steps."),
            ],
        )
        .task("Write concise release note")
        .judge("Sonnet 4.5")
        .w(px(width))
        .on_pick(|_, _, _| {}),
        other => return Err(format!("unknown judge-bracket variant: {other}")),
    };

    if let Some(at) = pin.freeze {
        bracket = bracket.freeze_motion_at(at);
    }

    Ok(div().w(px(width)).child(bracket).into_any_element())
}

struct DemoView {
    picked: String,
}

impl Render for DemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this = cx.entity().clone();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                JudgeBracket::new("jb-demo", four_contenders(), settled_matches())
                    .task("Retry helper with jitter")
                    .judge("Sonnet 4.5")
                    .w(px(580.))
                    .on_pick(move |champ, _, cx| {
                        this.update(cx, |v, cx| {
                            v.picked = format!("Selected champion: {}", champ.name);
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.picked.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| DemoView {
        picked: "Click any match to inspect its head-to-head outputs, or click Use Claude Opus"
            .into(),
    })
    .into()
}
