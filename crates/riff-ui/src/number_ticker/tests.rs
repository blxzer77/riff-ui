use std::time::Duration;

use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::{NumberFormat, NumberTicker, TickerPart, split_parts};

#[test]
fn formats_decimals_currency_percent_and_non_finite() {
    assert_eq!(NumberFormat::decimal().format(48240.0), "48,240");
    assert_eq!(
        NumberFormat::currency("$").decimals(2).format(1234.5),
        "$1,234.50"
    );
    assert_eq!(NumberFormat::percent().decimals(1).format(0.984), "98.4%");
    assert_eq!(NumberFormat::decimal().format(f64::NAN), "–");
    assert_eq!(NumberFormat::decimal().format(f64::INFINITY), "–");
}

#[test]
fn splits_digits_keyed_from_right() {
    let parts = split_parts("$48,240");
    assert_eq!(
        parts,
        vec![
            TickerPart::Static {
                key: "s1".into(),
                ch: '$'
            },
            TickerPart::Digit {
                key: "d4".into(),
                digit: 4
            },
            TickerPart::Digit {
                key: "d3".into(),
                digit: 8
            },
            TickerPart::Static {
                key: "s0".into(),
                ch: ','
            },
            TickerPart::Digit {
                key: "d2".into(),
                digit: 2
            },
            TickerPart::Digit {
                key: "d1".into(),
                digit: 4
            },
            TickerPart::Digit {
                key: "d0".into(),
                digit: 0
            },
        ]
    );
}

struct Host {
    value: f64,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().p(px(16.)).child(
            NumberTicker::new("nt-test", self.value)
                .format(NumberFormat::currency("$"))
                .freeze(Duration::from_millis(900)),
        )
    }
}

#[gpui_kit::test]
fn renders_and_updates_value_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, _| Host { value: 48240.0 });
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("initial draw");

    view.update(vcx, |h, cx| {
        h.value = 51920.0;
        cx.notify();
    });
    vcx.refresh().expect("after update");
    vcx.run_until_parked();
}
