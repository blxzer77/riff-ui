use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::*;

#[test]
fn initials_and_row_splitting_match_spec() {
    assert_eq!(logo_initial("Vercel"), "V");
    assert_eq!(logo_initial("  øl "), "Ø");
    assert_eq!(logo_initial(""), "?");

    let logos = vec![
        MarqueeLogo::new("A"),
        MarqueeLogo::new("B"),
        MarqueeLogo::new("C"),
        MarqueeLogo::new("D"),
    ];
    let split = split_rows(&logos, 2, MarqueeDirection::Left);
    assert_eq!(split.len(), 2);
    assert_eq!(split[0].0.len(), 2);
    assert_eq!(split[0].0[0].name.as_ref(), "A");
    assert_eq!(split[0].0[1].name.as_ref(), "C");
    assert_eq!(split[0].1, 1.0);
    assert_eq!(split[1].0[0].name.as_ref(), "B");
    assert_eq!(split[1].0[1].name.as_ref(), "D");
    assert_eq!(split[1].1, -1.0);
}

#[gpui_kit::test]
fn clicking_linked_logo_fires_on_select(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let clicked: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let cb_log = clicked.clone();

    struct Host {
        log: Rc<RefCell<Vec<String>>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.log.clone();
            div().w(px(720.)).child(
                LogoMarquee::new(
                    "lm-test",
                    [
                        MarqueeLogo::new("Stripe").href("/stripe"),
                        MarqueeLogo::new("Linear").href("/linear"),
                    ],
                )
                .labels(MarqueeLabels::Beside)
                .reduced_motion(true)
                .on_select(move |l, _, _| log.borrow_mut().push(l.name.to_string()))
                .pin(LogoMarqueePin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host { log: cb_log });
    vcx.refresh().expect("draw");

    let stripe_b = vcx.update(|w, _| w.find_by_label("Stripe").bounds());
    vcx.simulate_click(stripe_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after click");
    assert_eq!(*clicked.borrow(), vec!["Stripe".to_owned()]);
}
