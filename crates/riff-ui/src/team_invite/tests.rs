use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::style::{Look, cursor_image, render_lines_image, sample_timeline};
use super::*;
use crate::theme::{RiffTheme, ThemeMode};

#[test]
fn timeline_matches_waiting_drag_and_joined_keyframes() {
    let waiting = sample_timeline(0.0, false);
    assert!((waiting.open_dash_opacity - 1.0).abs() < 1e-4);
    assert_eq!(waiting.joined_opacity, 0.0);
    assert!((waiting.slot_opacity - 1.0).abs() < 1e-4);
    assert!((waiting.node_c_x - 456.0).abs() < 1e-3);
    assert!((waiting.node_c_y - 281.0).abs() < 1e-3);
    assert_eq!(waiting.node_c_dot_scale, 0.0);
    assert!((waiting.cursor_opacity - 1.0).abs() < 1e-4);

    // Mid-drag (~28% of 4400ms = 1232ms): node lifted and moving toward (290, 245)
    let mid = sample_timeline(1232.0, false);
    assert!(mid.node_c_x < 456.0 && mid.node_c_x > 290.0);
    assert!((mid.node_c_lift - 1.0).abs() < 1e-4);

    // Joined (~63.6% of 4400ms = 2800ms): seated in slot, solid line drawn, dot full, cursor gone
    let joined = sample_timeline(2800.0, false);
    assert_eq!(joined.open_dash_opacity, 0.0);
    assert!((joined.joined_draw - 1.0).abs() < 1e-4);
    assert!((joined.joined_opacity - 1.0).abs() < 1e-4);
    assert_eq!(joined.slot_opacity, 0.0);
    assert!((joined.node_c_x - 290.0).abs() < 1e-3);
    assert!((joined.node_c_y - 245.0).abs() < 1e-3);
    assert!((joined.node_c_dot_scale - 1.0).abs() < 1e-4);
    assert_eq!(joined.cursor_opacity, 0.0);

    // Reduced motion settles in joined state
    let reduced = sample_timeline(0.0, true);
    assert!((reduced.node_c_x - 290.0).abs() < 1e-3);
    assert!((reduced.node_c_dot_scale - 1.0).abs() < 1e-4);
}

#[test]
fn lines_and_cursor_rasterize_cleanly() {
    let look = Look::resolve(&RiffTheme::new(ThemeMode::Light));
    let w_img = render_lines_image(600, 400, &look, &sample_timeline(0.0, false));
    let j_img = render_lines_image(600, 400, &look, &sample_timeline(2800.0, false));
    let cur = cursor_image();
    assert_eq!(w_img.size(0).width.0, 600);
    assert_eq!(j_img.size(0).height.0, 400);
    assert!(cur.size(0).width.0 > 100);
    assert!(cur.size(0).height.0 > 100);
}

#[gpui_kit::test]
fn renders_waiting_and_joined_states_with_default_aria_label(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct Host {
        freeze_ms: u64,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let avatars = [
                TeamInviteAvatar::new().name("Ava"),
                TeamInviteAvatar::new().name("Liam"),
                TeamInviteAvatar::new().name("Maya"),
            ];
            div()
                .p_4()
                .child(
                    TeamInvite::new("ti-test", avatars)
                        .width(px(480.))
                        .pin(TeamInvitePin {
                            freeze: Some(Duration::from_millis(self.freeze_ms)),
                        }),
                )
        }
    }

    let (view, vcx) = cx.add_window_view(|_, _| Host { freeze_ms: 0 });
    vcx.refresh().expect("draw waiting");

    let expected =
        "Ava and Liam are connected; Maya is dragged into the empty slot and joins the team";
    let bounds = vcx.update(|w, _| w.find_by_label(expected).bounds());
    assert!((bounds.size.width.as_f32() - 480.0).abs() < 1.0);
    assert!((bounds.size.height.as_f32() - 320.0).abs() < 1.0);

    view.update(vcx, |this, cx| {
        this.freeze_ms = 2800;
        cx.notify();
    });
    vcx.refresh().expect("draw joined");
    assert!(!vcx.update(|w, _| w.find_all_by_label(expected).is_empty()));
}
