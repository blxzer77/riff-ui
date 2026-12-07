use gpui_kit::base::Root;
use gpui_kit::{AppContext as _, IntoElement, ParentElement as _, Styled, TestAppContext, div, px};

use super::FormField;

#[gpui_kit::test]
fn form_field_renders_required_optional_error_and_counter(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| ());
        let _ = view;
        let _ = window;
        Root::new(cx.new(|_| TestView), window, cx)
    });
    vcx.update(|w, cx| w.draw(cx).clear(cx));
}

struct TestView;

impl gpui_kit::Render for TestView {
    fn render(
        &mut self,
        _: &mut gpui_kit::Window,
        _: &mut gpui_kit::Context<Self>,
    ) -> impl IntoElement {
        div()
            .w(px(300.))
            .child(
                FormField::new("ff-req")
                    .label("Agent name")
                    .required(true)
                    .counter("12/40")
                    .child(div().h(px(36.)).child("control")),
            )
            .child(
                FormField::new("ff-err")
                    .label("Budget")
                    .optional(true)
                    .hint("Will be replaced")
                    .error("Too high")
                    .disabled(true)
                    .child(div().h(px(36.)).child("control")),
            )
    }
}
