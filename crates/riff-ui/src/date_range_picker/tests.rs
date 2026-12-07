use super::*;
use crate::civil::CivilDate;

#[test]
fn date_range_comparison_matches_previous_period_and_year() {
    let range = DateRange {
        start: CivilDate::new(2026, 9, 1).unwrap(),
        end: CivilDate::new(2026, 9, 30).unwrap(),
    };
    assert_eq!(range.format(), "Sep 1 – Sep 30, 2026");

    let prev = range.comparison(CompareMode::Previous).unwrap();
    assert_eq!(prev.start, CivilDate::new(2026, 8, 2).unwrap());
    assert_eq!(prev.end, CivilDate::new(2026, 8, 31).unwrap());

    let yr = range.comparison(CompareMode::Year).unwrap();
    assert_eq!(yr.start, CivilDate::new(2025, 9, 1).unwrap());
    assert_eq!(yr.end, CivilDate::new(2025, 9, 30).unwrap());
    assert!(range.comparison(CompareMode::Off).is_none());
}

#[test]
fn date_range_default_presets_cover_eight_windows() {
    let presets = default_presets();
    assert_eq!(presets.len(), 8);
    let today = CivilDate::new(2026, 11, 25).unwrap();
    let d30 = (presets[3].range)(today);
    assert_eq!(d30.start.span_days(d30.end), 30);
    assert_eq!(d30.end, today);
}
