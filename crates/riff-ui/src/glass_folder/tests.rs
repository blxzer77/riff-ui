use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, px};

use crate::theme::{ThemeMode, set_mode};

use super::style::{doc_poses, eval_ease};
use super::{DEFAULT_LABEL, GlassFolder};

struct Host {
    hovered: bool,
    width: f32,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        GlassFolder::new("gf-test")
            .width(px(self.width))
            .pinned_hover(self.hovered)
    }
}

#[test]
fn doc_poses_match_upstream_resting_and_hovered_values() {
    let rest = doc_poses(0.0);
    assert_eq!((rest[0].tx, rest[0].ty, rest[0].rot_deg), (40.0, 80.0, 6.0));
    assert_eq!(
        (rest[1].tx, rest[1].ty, rest[1].rot_deg),
        (280.0, 80.0, 6.0)
    );
    assert_eq!(
        (rest[2].tx, rest[2].ty, rest[2].rot_deg),
        (160.0, 66.0, -4.0)
    );

    let hover = doc_poses(1.0);
    assert_eq!(
        (hover[0].tx, hover[0].ty, hover[0].rot_deg),
        (32.0, 70.0, 9.0)
    );
    assert_eq!(
        (hover[1].tx, hover[1].ty, hover[1].rot_deg),
        (286.0, 76.0, 5.0)
    );
    assert_eq!(
        (hover[2].tx, hover[2].ty, hover[2].rot_deg),
        (166.0, 52.0, -7.0)
    );
}

#[test]
fn easing_endpoints_and_monotonicity() {
    assert_eq!(eval_ease(0.0), 0.0);
    assert_eq!(eval_ease(1.0), 1.0);
    assert!(eval_ease(0.5) > 0.7);
    assert!(!DEFAULT_LABEL.is_empty());
}

#[gpui_kit::test]
fn renders_glass_folder_light_and_dark(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| set_mode(mode, cx));
        for hovered in [false, true] {
            let (_view, vcx) = cx.add_window_view(|_, _| Host {
                hovered,
                width: 320.0,
            });
            vcx.run_until_parked();
        }
    }
}
