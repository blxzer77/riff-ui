use super::{Notice, NoticeAction, NoticePattern, NotificationStack, pattern_mask_alpha};

#[test]
fn pattern_mask_alpha_is_strong_at_top_right_and_zero_at_bottom_left() {
    assert!((pattern_mask_alpha(220., 0.) - 1.).abs() < 0.001);
    assert!((pattern_mask_alpha(0., 160.) - 0.).abs() < 0.001);
    let mid = pattern_mask_alpha(150., 58.);
    assert!(mid > 0.2 && mid < 0.9);
}

#[test]
fn notice_and_stack_builders_populate_fields() {
    let notice = Notice::new("m1", "Scheduled maintenance", "Offline Sunday 02:00 UTC.")
        .badge("Notice")
        .pattern(NoticePattern::Grid)
        .action(
            NoticeAction::new("View status")
                .href("/status")
                .external(true),
        );
    assert_eq!(notice.badge.as_deref(), Some("Notice"));
    assert_eq!(notice.pattern, NoticePattern::Grid);
    assert!(notice.action.as_ref().unwrap().external);

    let stack = NotificationStack::new("ns", [notice]);
    assert_eq!(stack.notices.len(), 1);
}
