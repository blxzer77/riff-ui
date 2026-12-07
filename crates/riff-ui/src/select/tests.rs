use super::*;

#[test]
fn select_metrics_match_sizes() {
    let sm = SelectMetrics::for_size(SelectSize::Sm, 7.);
    let md = SelectMetrics::for_size(SelectSize::Md, 7.);
    let lg = SelectMetrics::for_size(SelectSize::Lg, 7.);
    assert_eq!(sm.height, px(32.));
    assert_eq!(md.height, px(36.));
    assert_eq!(lg.height, px(40.));
    assert_eq!(sm.radius, px(6.));
    assert_eq!(md.radius, px(7.));
    assert_eq!(lg.radius, px(9.));
}

#[test]
fn select_error_marks_invalid() {
    let s = Select::new("s").error("Pick a model");
    assert!(s.invalid);
    assert_eq!(s.error.as_deref(), Some("Pick a model"));
}
