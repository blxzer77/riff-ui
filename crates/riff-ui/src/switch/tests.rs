use super::*;

#[test]
fn switch_size_dimensions() {
    assert_eq!(SwitchSize::Sm.dims(), (26., 16.));
    assert_eq!(SwitchSize::Md.dims(), (32., 20.));
}

#[test]
fn switch_builders_set_props() {
    let sw = Switch::new("sw")
        .label("Email alerts")
        .description("Weekly summary")
        .placement(SwitchPlacement::End)
        .size(SwitchSize::Sm)
        .default_checked(true)
        .disabled(true);
    assert_eq!(sw.placement, SwitchPlacement::End);
    assert_eq!(sw.size, SwitchSize::Sm);
    assert!(sw.default_checked);
    assert!(sw.disabled);
    assert_eq!(sw.label.as_deref(), Some("Email alerts"));
    assert_eq!(sw.description.as_deref(), Some("Weekly summary"));
}
