use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::ai_answer::{
    AiAnswer, AiAnswerPhase, AiAnswerPin, AnswerFeedback, AnswerSource, SourceBrand,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

fn all_sources() -> Vec<AnswerSource> {
    vec![
        AnswerSource::new("Notion", "Offsite plan – shortlist and budget")
            .href("https://www.notion.so")
            .brand(SourceBrand::Notion)
            .snippet(
                "Shortlist: Alfama, Baixa, LX Factory. Budget €4,500 for three nights, 12 people. Must be walkable to the venue.",
            ),
        AnswerSource::new("Slack", "#team-offsite – who can make which dates")
            .href("https://slack.com")
            .brand(SourceBrand::Slack)
            .snippet(
                "14–16 May works for everyone. Jonas: \"I can only fly in on the 15th, will join for day two and three.\"",
            ),
        AnswerSource::new("Wikipedia", "Alfama – the oldest district of Lisbon")
            .href("https://en.wikipedia.org/wiki/Alfama")
            .brand(SourceBrand::Wikipedia)
            .snippet(
                "Alfama is the oldest district of Lisbon, spreading on the slope between the São Jorge Castle and the Tejo river.",
            ),
        AnswerSource::new("Google Flights", "BER and MUC → LIS, Thursday 14 May")
            .href("https://www.google.com/travel/flights")
            .brand(SourceBrand::Google)
            .snippet(
                "Direct flights from Berlin (07:05 → 09:50) and Munich (07:40 → 10:15). Round trip from €184.",
            ),
        AnswerSource::new("Airbnb", "Two linked houses in Alfama, sleeps 14")
            .href("https://www.airbnb.com")
            .brand(SourceBrand::Airbnb)
            .snippet(
                "€2,880 for 3 nights · 7 bedrooms · rooftop terrace with river view · only 1 weekend left in May.",
            ),
        AnswerSource::new("Booking.com", "Hotels in Baixa for 12 guests")
            .href("https://www.booking.com")
            .brand(SourceBrand::Booking)
            .snippet(
                "Best match: Hotel Baixa Lisboa, 12 rooms, €3,640 for 3 nights incl. breakfast and a meeting room.",
            ),
    ]
}

const OFFSITE_ANSWER: &str = "**Alfama** is the best fit for the 12-person offsite: walkable, quiet in the mornings and inside the budget you set [1][3].

- **Dates:** 14–16 May works for everyone, Jonas joins on day two [2].
- **Stay:** two linked houses in Alfama come to €2,880 for three nights, about 20% less than the hotel [5][6].
- **Flights:** direct flights from Berlin and Munich land before 10:30, so day one can start after lunch [4].

Book the houses this week – only one May weekend is still free [5].";

const COMPACT_ANSWER: &str = "**Alfama** is the best fit for the 12-person offsite: walkable, quiet in the mornings and inside the budget you set [1][3].

- **Dates:** 14–16 May works for everyone, Jonas joins on day two [2].";

const COMPARE_ANSWER: &str = "The **houses** win on price and space, the **hotel** on convenience [5][6].

- **Price:** €2,880 for the houses against €3,640 for the hotel, both for three nights [5][6].
- **Working space:** the houses have a rooftop terrace and two living rooms; the hotel adds a bookable meeting room [5][6].
- **Breakfast:** included at the hotel, at the houses you'd plan a caterer for the mornings [6].

For a team that wants to work together, the houses are the better choice [1].";

const AGENDA_ANSWER: &str = "A light agenda that works around Jonas arriving on day two [2]:

- **Thursday:** land before 10:30, lunch in Alfama, afternoon walk and a team dinner [4][3].
- **Friday:** strategy morning on the rooftop, Jonas joins at noon, workshops in the afternoon [2][5].
- **Saturday:** planning wrap-up, then a free afternoon before the evening flights [1].

I kept the mornings for focused work and the afternoons for time together.";

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(
            key,
            "framed" | "width" | "preset" | "streaming" | "pin_feedback"
        ) {
            return Err(format!("unknown ai-answer prop: {key}"));
        }
    }

    let framed = props.bool_or("framed", false);
    let width = props.f32("width").unwrap_or(580.0);
    let preset = props.str("preset").unwrap_or("offsite");
    let streaming = props.bool_or("streaming", false);
    let pin_feedback = match props.str("pin_feedback") {
        None => None,
        Some("up") => Some(AnswerFeedback::Up),
        Some("down") => Some(AnswerFeedback::Down),
        Some(other) => return Err(format!("unknown pin_feedback value: {other}")),
    };

    let (sources, answer, follow_ups): (Vec<AnswerSource>, &str, Vec<&str>) = match preset {
        "offsite" => (
            all_sources(),
            OFFSITE_ANSWER,
            vec![
                "Compare the houses with the hotel",
                "Draft a three-day agenda",
            ],
        ),
        "compact" => (
            all_sources().into_iter().take(3).collect(),
            COMPACT_ANSWER,
            vec![],
        ),
        other => return Err(format!("unknown preset value: {other}")),
    };

    let mut ans = AiAnswer::new(
        id.to_owned(),
        "Where should we hold the team offsite in Lisbon?",
        sources,
        answer,
    )
    .framed(framed)
    .streaming(streaming)
    .animate(false)
    .width(px(width))
    .follow_ups(follow_ups);

    let phase_pin = if streaming {
        Some(AiAnswerPhase::Writing)
    } else {
        Some(AiAnswerPhase::Done)
    };
    ans = ans.pin(AiAnswerPin {
        phase: phase_pin,
        elapsed_secs: Some(0.1),
        feedback: pin_feedback,
        freeze: pin.freeze,
        ..Default::default()
    });

    Ok(ans.into_any_element())
}

struct AiAnswerDemoView {
    active_idx: usize,
    last_event: String,
}

impl Render for AiAnswerDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let questions = [
            (
                "Where should we hold the team offsite in Lisbon?",
                OFFSITE_ANSWER,
            ),
            ("Compare the houses with the hotel", COMPARE_ANSWER),
            ("Draft a three-day agenda", AGENDA_ANSWER),
        ];
        let (question, answer) = questions[self.active_idx];
        let follow_ups: Vec<&str> = questions
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != self.active_idx)
            .map(|(_, (q, _))| *q)
            .collect();

        let this = cx.entity().clone();
        let this_fb = cx.entity().clone();
        let this_copy = cx.entity().clone();

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                AiAnswer::new("ai-answer-demo", question, all_sources(), answer)
                    .framed(true)
                    .follow_ups(follow_ups)
                    .on_follow_up(move |q, _, cx| {
                        this.update(cx, |v, cx| {
                            if let Some(idx) = questions.iter().position(|(title, _)| *title == q) {
                                v.active_idx = idx;
                            }
                            v.last_event = format!("Follow-up: {q}");
                            cx.notify();
                        });
                    })
                    .on_feedback(move |val, reason, _, cx| {
                        this_fb.update(cx, |v, cx| {
                            v.last_event = format!("Feedback: {val:?} ({reason:?})");
                            cx.notify();
                        });
                    })
                    .on_copy(move |text, _, cx| {
                        this_copy.update(cx, |v, cx| {
                            v.last_event = format!("Copied {} chars", text.len());
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.last_event.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| AiAnswerDemoView {
        active_idx: 0,
        last_event: "Hover citation chips or click follow-ups / feedback buttons".into(),
    })
    .into()
}
