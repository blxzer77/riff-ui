use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::*;

#[test]
fn initials_dealing_and_breakpoints_match_spec() {
    assert_eq!(author_initials("Mara Lindqvist"), "ML");
    assert_eq!(author_initials("Sofia Ana Marin"), "SM");
    assert_eq!(author_initials("Theo"), "T");
    assert_eq!(author_initials("   "), "?");

    assert_eq!(responsive_columns(900.0), 3);
    assert_eq!(responsive_columns(600.0), 2);
    assert_eq!(responsive_columns(400.0), 1);

    let items = vec![
        Testimonial::new("q1", "A"),
        Testimonial::new("q2", "B"),
        Testimonial::new("q3", "C"),
        Testimonial::new("q4", "D"),
    ];
    let dealt = deal_columns(&items, 3);
    assert_eq!(dealt.len(), 3);
    assert_eq!(dealt[0].len(), 2);
    assert_eq!(dealt[1].len(), 1);
    assert_eq!(dealt[2].len(), 1);
}

#[gpui_kit::test]
fn empty_and_populated_walls_render_accessible_labels(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(900.)).child(
                TestimonialWall::new(
                    "tw-test",
                    [
                        Testimonial::new("Fast and clean.", "Mara Lindqvist")
                            .role("VP Engineering")
                            .company("Northwind")
                            .rating(5)
                            .verified(true),
                        Testimonial::new("Zero layout drift.", "Jonas Weber")
                            .role("Design Lead")
                            .company("Lumen")
                            .rating(4),
                    ],
                )
                .columns(2)
                .height(px(360.))
                .pin(TestimonialWallPin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");
    assert!(!vcx.update(|w, _| w.find_all_by_label("Customer testimonials").is_empty()));
    assert!(!vcx.update(|w, _| w.find_all_by_label("Mara Lindqvist").is_empty()));
    assert!(!vcx.update(|w, _| w.find_all_by_label("Jonas Weber").is_empty()));
}
