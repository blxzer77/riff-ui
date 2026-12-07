use super::*;

#[test]
fn format_and_parse_number_supports_grouping_decimals_and_percent() {
    assert_eq!(
        format_number(
            32000.,
            NumberFormatOptions {
                use_grouping: true,
                ..Default::default()
            }
        ),
        "32,000"
    );
    assert_eq!(
        format_number(25., NumberFormatOptions::decimals(2, 2)),
        "25.00"
    );
    assert_eq!(format_number(0.25, NumberFormatOptions::percent()), "25%");
    assert_eq!(parse_number("32,000", false), Ok(Some(32000.)));
    assert_eq!(parse_number("25%", true), Ok(Some(0.25)));
    assert_eq!(parse_number("", false), Ok(None));
    assert!(parse_number("abc", false).is_err());
}

#[test]
fn nudge_value_snaps_to_grid_from_min() {
    assert_eq!(nudge_value(None, 1, 5., 5., Some(10.), Some(100.)), 10.);
    assert_eq!(
        nudge_value(Some(12.), 1, 5., 5., Some(10.), Some(100.)),
        15.
    );
    assert_eq!(
        nudge_value(Some(12.), -1, 5., 5., Some(10.), Some(100.)),
        10.
    );
    assert_eq!(
        nudge_value(Some(98.), 1, 5., 5., Some(10.), Some(100.)),
        100.
    );
}
