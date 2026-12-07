use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::smart_recommendation::{Recommendation, SmartRecommendation};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

fn default_options() -> Vec<Recommendation> {
    vec![
        Recommendation::new(
            "incremental",
            "Incremental sync",
            "Only 4% of rows changed since yesterday – runs in under 20 seconds.",
            3,
        ),
        Recommendation::new(
            "batch",
            "Hourly batch",
            "Groups updates on the hour to reduce API calls.",
            2,
        ),
        Recommendation::new(
            "full",
            "Full refresh",
            "Rebuilds every table from scratch (~14 min).",
            1,
        ),
    ]
}

fn collapsed_options() -> Vec<Recommendation> {
    vec![Recommendation::new(
        "aws",
        "AWS backup",
        "Matches your region policy with automatic encryption.",
        2,
    )]
}

fn weak_options() -> Vec<Recommendation> {
    vec![
        Recommendation::new(
            "nightly",
            "Nightly window",
            "Traffic data is still sparse; review again after a full week.",
            1,
        ),
        Recommendation::new(
            "manual",
            "Manual run",
            "Wait until you trigger the first migration yourself.",
            0,
        ),
    ]
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(key, "variant" | "title" | "default_open") {
            return Err(format!("unknown smart-recommendation prop: {key}"));
        }
    }
    let options = match props.str("variant").unwrap_or("default") {
        "default" => default_options(),
        "collapsed" => collapsed_options(),
        "weak" => weak_options(),
        other => return Err(format!("unknown smart-recommendation variant: {other}")),
    };
    let mut rec = SmartRecommendation::new(id.to_owned(), options)
        .default_open(props.bool_or("default_open", true));
    if let Some(title) = props.str("title") {
        rec = rec.title(title.to_owned());
    }
    Ok(div().w(px(440.)).child(rec).into_any_element())
}

struct SmartRecDemoView {
    status: String,
}

impl Render for SmartRecDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let this_a = cx.entity().clone();
        let this_u = cx.entity().clone();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                SmartRecommendation::new("sr-demo", default_options())
                    .on_accept(move |opt, _, cx| {
                        this_a.update(cx, |v, cx| {
                            v.status = format!("Accepted: {} (signal {})", opt.label, opt.signal);
                            cx.notify();
                        });
                    })
                    .on_undo(move |opt, _, cx| {
                        this_u.update(cx, |v, cx| {
                            v.status = format!("Undone: {}", opt.label);
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.status.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| SmartRecDemoView {
        status: "Open Alternatives to switch suggestions, or Accept with Undo".into(),
    })
    .into()
}
