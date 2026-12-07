use super::*;

#[test]
fn time_picker_flexible_parser_handles_common_inputs() {
    assert_eq!(parse_flexible_time("9"), Some(9 * 60));
    assert_eq!(parse_flexible_time("930"), Some(9 * 60 + 30));
    assert_eq!(parse_flexible_time("9:30 pm"), Some(21 * 60 + 30));
    assert_eq!(parse_flexible_time("21.30"), Some(21 * 60 + 30));
    assert_eq!(parse_flexible_time("12:15 am"), Some(15));
    assert_eq!(parse_flexible_time("9h45"), Some(9 * 60 + 45));
    assert_eq!(parse_flexible_time("25:00"), None);
    assert_eq!(parse_flexible_time("foo"), None);
}

#[test]
fn time_picker_formats_cycles_and_generates_steps() {
    assert_eq!(format_display_time(9 * 60 + 5, HourCycle::H12), "9:05 AM");
    assert_eq!(format_display_time(21 * 60 + 30, HourCycle::H12), "9:30 PM");
    assert_eq!(format_display_time(21 * 60 + 30, HourCycle::H24), "21:30");

    let list = generate_times(9 * 60, 10 * 60, 30);
    assert_eq!(list, vec![9 * 60, 9 * 60 + 30, 10 * 60]);
}
