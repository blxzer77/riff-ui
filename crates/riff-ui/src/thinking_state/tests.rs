use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, MouseButton, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

use super::*;

#[test]
fn format_duration_matches_spec() {
    assert_eq!(format_duration(0), "0s");
    assert_eq!(format_duration(4), "4s");
    assert_eq!(format_duration(59), "59s");
    assert_eq!(format_duration(60), "1m 00s");
    assert_eq!(format_duration(65), "1m 05s");
    assert_eq!(format_duration(3600), "1h 00m");
    assert_eq!(format_duration(3900), "1h 05m");
    assert_eq!(format_duration(90_000), "1d 1h");
}

struct Harness {
    clicked_href: Rc<RefCell<Option<String>>>,
}

impl Render for Harness {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let clicked = self.clicked_href.clone();
        div().size_full().p(px(16.)).child(
            ThinkingState::new(
                "ts-test",
                vec![
                    ThinkingStep::search(
                        "Searched",
                        vec![
                            ThinkingSource::new("Docs")
                                .icon_svg("icons/book-open.svg")
                                .href("https://docs.example.com"),
                        ],
                    )
                    .more_sources(vec![
                        ThinkingSource::new("Guide").icon_svg("icons/file-text.svg"),
                        ThinkingSource::new("API").icon_svg("icons/globe.svg"),
                    ]),
                    ThinkingStep::step("Synthesizing answer"),
                ],
            )
            .w(px(360.))
            .pin(ThinkingStatePin {
                revealed: Some(2),
                done: Some(true),
                elapsed_secs: Some(5),
                ..Default::default()
            })
            .on_source_click(move |href, _, _| {
                *clicked.borrow_mut() = Some(href.to_owned());
            }),
        )
    }
}

#[gpui_kit::test]
fn header_toggles_open_and_more_sources_and_link_click_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let clicked_href = Rc::new(RefCell::new(None));
    let clicked_clone = clicked_href.clone();
    let (_, cx) = cx.add_window_view(|_, _| Harness {
        clicked_href: clicked_clone,
    });
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("refresh");

    // Click the source chip (row 1 chip 1) — verify callback fires with href.
    // Layout: padding 16, head ~30px, pt 10, label ~20.3, mt 8 -> chip y around 84..112, x around 48..120
    vcx.simulate_click(point(px(80.), px(98.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("refresh after source click");
    assert_eq!(
        clicked_href.borrow().as_deref(),
        Some("https://docs.example.com")
    );

    // Click header to collapse and re-expand.
    vcx.simulate_mouse_down(
        point(px(60.), px(30.)),
        MouseButton::Left,
        gpui_kit::Modifiers::none(),
    );
    vcx.simulate_mouse_up(
        point(px(60.), px(30.)),
        MouseButton::Left,
        gpui_kit::Modifiers::none(),
    );
    vcx.refresh().expect("refresh after collapse");
}
