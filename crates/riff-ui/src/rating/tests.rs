use super::*;

#[test]
fn rating_clamps_max_and_preserves_size_metrics() {
    let r = Rating::new("r").max(99).size(RatingSize::Lg);
    assert_eq!(r.max, 50);
    let sm = RatingMetrics::for_size(RatingSize::Sm, false);
    let lg = RatingMetrics::for_size(RatingSize::Lg, true);
    assert_eq!(sm.star_size, px(16.));
    assert_eq!(sm.thumb_btn, px(28.));
    assert_eq!(lg.star_size, px(26.));
    assert_eq!(lg.star_pad, px(0.));
}

#[test]
fn rating_thumbs_builder_sets_variant() {
    let r = Rating::new("t")
        .thumbs()
        .default_thumb_value(ThumbChoice::Up)
        .thumb_labels("Helpful", "Unhelpful");
    assert_eq!(r.variant, RatingVariant::Thumbs);
    assert_eq!(r.default_thumb_value, Some(ThumbChoice::Up));
    assert_eq!(r.up_label.as_ref(), "Helpful");
    assert_eq!(r.down_label.as_ref(), "Unhelpful");
}
