use super::*;

#[test]
fn segmented_control_dedupes_values() {
    let sc = SegmentedControl::new("sc").options([
        SegmentOption::new("day", "Day"),
        SegmentOption::new("day", "Duplicate"),
        SegmentOption::new("week", "Week"),
    ]);
    assert_eq!(sc.options.len(), 2);
    assert_eq!(sc.options[0].label.as_deref(), Some("Day"));
    assert_eq!(sc.options[1].value.as_ref(), "week");
}

#[test]
fn segmented_control_metrics_match_sizes() {
    let sm = SegMetrics::for_size(SegmentedControlSize::Sm, 7., 5.);
    let md = SegMetrics::for_size(SegmentedControlSize::Md, 7., 5.);
    let lg = SegMetrics::for_size(SegmentedControlSize::Lg, 7., 5.);
    assert_eq!(sm.opt_h, px(26.));
    assert_eq!(md.opt_h, px(30.));
    assert_eq!(lg.opt_h, px(36.));
    assert_eq!(sm.outer_radius, px(6.));
    assert_eq!(md.outer_radius, px(8.));
    assert_eq!(lg.outer_radius, px(10.));
    assert_eq!(md.badge_radius, px(4.));
}
