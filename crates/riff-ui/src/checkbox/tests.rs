use super::*;

#[test]
fn checkbox_error_implies_invalid() {
    let cb = Checkbox::new("cb").error("Required");
    assert!(cb.invalid);
    assert_eq!(cb.error.as_deref(), Some("Required"));
}

#[test]
fn checkbox_empty_error_does_not_mark_invalid() {
    let cb = Checkbox::new("cb").error("");
    assert!(!cb.invalid);
    assert!(cb.error.is_none());
}

#[test]
fn checkbox_builders_configure_state() {
    let cb = Checkbox::new("cb")
        .label("Accept terms")
        .description("Applies to workspace")
        .default_checked(true)
        .indeterminate(false)
        .card()
        .disabled(true);
    assert_eq!(cb.variant, CheckboxVariant::Card);
    assert!(cb.default_checked);
    assert!(cb.disabled);
    assert_eq!(cb.label.as_deref(), Some("Accept terms"));
    assert_eq!(cb.description.as_deref(), Some("Applies to workspace"));
}
