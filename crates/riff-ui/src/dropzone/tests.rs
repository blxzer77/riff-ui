use super::*;

#[test]
fn dropzone_formats_bytes_and_validates_files() {
    assert_eq!(format_bytes(512), "512\u{00a0}B");
    assert_eq!(format_bytes(4096), "4\u{00a0}KB");
    assert_eq!(format_bytes(1_500_000), "1.4\u{00a0}MB");

    let dz = Dropzone::new("test-dz")
        .accept([".pdf", ".png"])
        .max_size(Some(1024));
    assert_eq!(dz.validate_file("spec.pdf", 500), None);
    assert_eq!(
        dz.validate_file("video.mp4", 500).as_deref(),
        Some(".mp4 files aren't supported")
    );
    assert_eq!(
        dz.validate_file("big.png", 2048).as_deref(),
        Some("Too large – max 1\u{00a0}KB")
    );
}
