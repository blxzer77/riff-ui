use std::time::Duration;

use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::{ShimmerText, Skeleton};

struct Harness;

impl Render for Harness {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                Skeleton::new()
                    .width(px(40.))
                    .circle(true)
                    .freeze(Duration::from_millis(700)),
            )
            .child(
                Skeleton::new()
                    .width(px(220.))
                    .height(px(14.))
                    .freeze(Duration::from_millis(700)),
            )
            .child(
                ShimmerText::new("Thinking through your request…")
                    .duration(2.0)
                    .freeze(Duration::from_millis(900)),
            )
            .child(ShimmerText::new("Static reduced motion").reduce_motion(true))
    }
}

#[gpui_kit::test]
fn skeleton_and_shimmer_text_render_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_view, cx) = cx.add_window_view(|_, _| Harness);
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("initial draw");
    vcx.run_until_parked();
}
