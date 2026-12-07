use super::*;

#[test]
fn sanitize_code_handles_fullwidth_and_alphanumeric() {
    assert_eq!(sanitize_code("１２-３ 4a", true, 6), "1234");
    assert_eq!(sanitize_code("ab-12", false, 6), "AB12");
    assert_eq!(sanitize_code("12345678", true, 6), "123456");
}

#[test]
fn format_clock_handles_seconds_hours_days() {
    assert_eq!(format_clock(24), "0:24");
    assert_eq!(format_clock(3900), "1:05:00");
    assert_eq!(format_clock(90000), "1d 1h");
}

#[test]
fn sep_breaks_middle_and_every() {
    assert_eq!(sep_breaks(6, OtpSeparator::None), Vec::<usize>::new());
    assert_eq!(sep_breaks(6, OtpSeparator::Middle), vec![3]);
    assert_eq!(sep_breaks(8, OtpSeparator::Every(2)), vec![2, 4, 6]);
}
