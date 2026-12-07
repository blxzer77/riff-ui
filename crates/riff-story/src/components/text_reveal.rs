//! Text Reveal: story cells and live replayable headline & paragraph demo.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use riff_ui::button::{Button, ButtonSize};
use riff_ui::text_reveal::{TextReveal, TextRevealAs, TextRevealBy};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "text",
    "by",
    "stagger",
    "delay",
    "duration",
    "as",
    "once",
    "width",
    "fontSize",
    "fontWeight",
    "lineHeight",
];

fn parse_by(s: &str) -> Result<TextRevealBy, String> {
    match s {
        "word" => Ok(TextRevealBy::Word),
        "char" => Ok(TextRevealBy::Char),
        other => Err(format!("unknown by {other:?}")),
    }
}

fn parse_as(s: &str) -> Result<TextRevealAs, String> {
    match s {
        "p" => Ok(TextRevealAs::P),
        "h1" => Ok(TextRevealAs::H1),
        "h2" => Ok(TextRevealAs::H2),
        "h3" => Ok(TextRevealAs::H3),
        "span" => Ok(TextRevealAs::Span),
        other => Err(format!("unknown as {other:?}")),
    }
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let text = props
        .str("text")
        .ok_or_else(|| "missing text prop".to_string())?;

    let mut tr = TextReveal::new(text.to_owned()).id(SharedString::from(format!("story-{id}")));

    if let Some(by) = props.str("by") {
        tr = tr.by(parse_by(by)?);
    }
    if let Some(stagger) = props.f32("stagger") {
        tr = tr.stagger_ms(stagger);
    }
    if let Some(delay) = props.f32("delay") {
        tr = tr.delay_ms(delay);
    }
    if let Some(duration) = props.f32("duration") {
        tr = tr.duration_ms(duration);
    }
    if let Some(as_el) = props.str("as") {
        tr = tr.as_element(parse_as(as_el)?);
    }
    if props.keys().any(|k| k == "once") {
        tr = tr.once(props.bool("once"));
    }
    if let Some(at) = pin.freeze {
        tr = tr.freeze_motion_at(at);
    }

    let font_size = px(props.f32("fontSize").unwrap_or(16.));
    let line_height = px(props.f32("lineHeight").unwrap_or(22.));
    let weight = match props.i64("fontWeight").unwrap_or(400) {
        500 => FontWeight::MEDIUM,
        600 => FontWeight::SEMIBOLD,
        700 => FontWeight::BOLD,
        _ => FontWeight::NORMAL,
    };

    Ok(div()
        .when_some(props.f32("width"), |d, w| d.w(px(w)))
        .text_size(font_size)
        .line_height(line_height)
        .font_weight(weight)
        .child(tr)
        .into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

#[derive(Default)]
struct Demo {
    replay_gen: usize,
    by_char: bool,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let by = if self.by_char {
            TextRevealBy::Char
        } else {
            TextRevealBy::Word
        };
        let stagger = if self.by_char { 22.0 } else { 55.0 };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w(px(460.))
            .child(
                div()
                    .text_size(px(28.))
                    .line_height(px(34.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.ink)
                    .child(
                        TextReveal::new("Interfaces that arrive gently.")
                            .id(("trv-demo-head", self.replay_gen))
                            .by(by)
                            .stagger_ms(stagger)
                            .as_element(TextRevealAs::H2),
                    ),
            )
            .child(
                div()
                    .text_size(px(15.))
                    .line_height(px(22.))
                    .text_color(theme.muted)
                    .child(
                        TextReveal::new(
                            "Each piece rises softly into place while Gaussian blur resolves into crisp ink.",
                        )
                        .id(("trv-demo-body", self.replay_gen))
                        .by(TextRevealBy::Word)
                        .delay_ms(160.0)
                        .stagger_ms(32.0)
                        .as_element(TextRevealAs::P),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("trv-replay")
                            .secondary()
                            .size(ButtonSize::Sm)
                            .label("Replay")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.replay_gen += 1;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("trv-mode")
                            .secondary()
                            .size(ButtonSize::Sm)
                            .label(if self.by_char {
                                "Mode: Char"
                            } else {
                                "Mode: Word"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.by_char = !this.by_char;
                                this.replay_gen += 1;
                                cx.notify();
                            })),
                    ),
            )
    }
}
