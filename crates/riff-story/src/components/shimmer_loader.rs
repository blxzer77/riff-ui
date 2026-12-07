use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px, relative,
};
use riff_ui::shimmer_loader::{ShimmerText, Skeleton};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

pub fn cell(_id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(key, "kind" | "width" | "text" | "duration") {
            return Err(format!("unknown shimmer-loader prop: {key}"));
        }
    }

    let kind = props.str("kind").unwrap_or("card");
    match kind {
        "text" => {
            let text = props.str("text").unwrap_or("Thinking…").to_owned();
            let duration = props.f32("duration").unwrap_or(2.0);
            let mut el = ShimmerText::new(text).duration(duration);
            if let Some(at) = pin.freeze {
                el = el.freeze(at);
            }
            Ok(el.into_any_element())
        }
        "card" => {
            let width = props.f32("width").unwrap_or(320.0);
            let mk = |mut s: Skeleton| {
                if let Some(at) = pin.freeze {
                    s = s.freeze(at);
                }
                s
            };
            Ok(div()
                .w(px(width))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(mk(Skeleton::new().width(px(40.)).circle(true)))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .child(mk(Skeleton::new().width(relative(0.60)).height(px(12.))))
                                .child(mk(Skeleton::new().width(relative(0.40)).height(px(10.)))),
                        ),
                )
                .child(mk(Skeleton::new().height(px(12.))))
                .child(mk(Skeleton::new().width(relative(0.85)).height(px(12.))))
                .child(mk(Skeleton::new().width(relative(0.65)).height(px(12.))))
                .into_any_element())
        }
        other => Err(format!("unknown kind value: {other}")),
    }
}

struct ShimmerDemoView;

impl Render for ShimmerDemoView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(
                div()
                    .w(px(360.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(Skeleton::new().width(px(40.)).circle(true))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.))
                                    .child(Skeleton::new().width(relative(0.60)).height(px(12.)))
                                    .child(Skeleton::new().width(relative(0.40)).height(px(10.))),
                            ),
                    )
                    .child(Skeleton::new().height(px(12.)))
                    .child(Skeleton::new().width(relative(0.85)).height(px(12.)))
                    .child(Skeleton::new().width(relative(0.65)).height(px(12.))),
            )
            .child(ShimmerText::new("Thinking through your request…").text_size(px(15.)))
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| ShimmerDemoView).into()
}
