use gpui_kit::px;

use super::*;
use crate::civil::{CivilDate, month_grid_6x7};
use crate::theme::{RiffTheme, ThemeMode};

#[test]
fn date_picker_grid_is_always_six_weeks_with_custom_week_start() {
    let nov = CivilDate::new(2026, 11, 1).unwrap();
    let sun = month_grid_6x7(nov, 0);
    assert_eq!(sun[0][0], CivilDate::new(2026, 11, 1).unwrap());
    let mon = month_grid_6x7(nov, 1);
    assert_eq!(mon[0][0], CivilDate::new(2026, 10, 26).unwrap());
    assert_eq!(mon[5][6], CivilDate::new(2026, 12, 6).unwrap());
}

#[test]
fn date_picker_month_stepping_respects_min_and_max() {
    let min = CivilDate::new(2026, 11, 5).unwrap();
    let max = CivilDate::new(2026, 12, 20).unwrap();
    let nov = CivilDate::new(2026, 11, 1).unwrap();
    let dec = CivilDate::new(2026, 12, 1).unwrap();
    assert!(!step_month_allowed(nov, -1, Some(min), Some(max)));
    assert!(step_month_allowed(nov, 1, Some(min), Some(max)));
    assert!(step_month_allowed(dec, -1, Some(min), Some(max)));
    assert!(!step_month_allowed(dec, 1, Some(min), Some(max)));
}

#[test]
fn date_picker_metrics_match_spec_heights() {
    let theme = RiffTheme::new(ThemeMode::Light);
    assert_eq!(
        DatePickerMetrics::for_size(DatePickerSize::Sm, &theme).height,
        px(32.)
    );
    assert_eq!(
        DatePickerMetrics::for_size(DatePickerSize::Md, &theme).height,
        px(36.)
    );
    assert_eq!(
        DatePickerMetrics::for_size(DatePickerSize::Lg, &theme).height,
        px(40.)
    );
}
