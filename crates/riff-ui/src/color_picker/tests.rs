use super::*;

#[test]
fn color_picker_parses_hex_and_rgb_variants() {
    assert_eq!(
        parse_css_color("#0190fe"),
        Some(RgbaColor {
            r: 1,
            g: 144,
            b: 254,
            a: 1.
        })
    );
    assert_eq!(
        parse_css_color("09f"),
        Some(RgbaColor {
            r: 0,
            g: 153,
            b: 255,
            a: 1.
        })
    );
    assert_eq!(
        parse_css_color("rgb(1, 144, 254)"),
        Some(RgbaColor {
            r: 1,
            g: 144,
            b: 254,
            a: 1.
        })
    );
    let with_a = parse_css_color("rgb(1 144 254 / 50%)").unwrap();
    assert!((with_a.a - 0.5).abs() < 1e-4);
    assert!(parse_css_color("not-a-color").is_none());
}

#[test]
fn color_picker_hsva_round_trip_preserves_hex() {
    let orig = RgbaColor {
        r: 1,
        g: 144,
        b: 254,
        a: 0.8,
    };
    let hsva = rgba_to_hsva(orig, 0., true, 0.);
    let back = hsva_to_rgba(hsva);
    assert_eq!(format_hex(back, true), "#0190fecc");
    assert_eq!(format_hex(back, false), "#0190fe");
}
