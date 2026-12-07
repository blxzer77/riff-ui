use super::{ScrollArea, ScrollOrientation, ScrollbarVisibility, thumb_geometry};

#[test]
fn thumb_geometry_computes_length_and_offset_with_min_clamp() {
    assert_eq!(thumb_geometry(200., 200., 0., 196.), None);
    let (len, off) = thumb_geometry(200., 400., 0., 196.).unwrap();
    assert_eq!(len, 98.);
    assert_eq!(off, 0.);

    let (len_mid, off_mid) = thumb_geometry(200., 400., 100., 196.).unwrap();
    assert_eq!(len_mid, 98.);
    assert!((off_mid - 49.).abs() < 0.01);

    // Very tall content clamps thumb to 24px min.
    let (min_len, _) = thumb_geometry(100., 5000., 0., 96.).unwrap();
    assert_eq!(min_len, 24.);
}

#[test]
fn builder_configures_orientation_and_visibility() {
    let sa = ScrollArea::new("sa")
        .orientation(ScrollOrientation::Both)
        .visibility(ScrollbarVisibility::Always)
        .fade(true)
        .accessibility_label("Logs");
    assert_eq!(sa.orientation, ScrollOrientation::Both);
    assert_eq!(sa.visibility, ScrollbarVisibility::Always);
    assert!(sa.fade);
    assert_eq!(sa.accessibility_label.as_deref(), Some("Logs"));
}
