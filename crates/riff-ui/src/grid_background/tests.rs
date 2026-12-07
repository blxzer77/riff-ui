use std::time::Duration;

use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::{GridBackground, GridDirection, edge_fade_alpha};

#[test]
fn edge_fade_is_solid_at_center_and_zero_at_corners() {
    assert!((edge_fade_alpha(150.0, 100.0, 300.0, 200.0, 70.0) - 1.0).abs() < 1e-4);
    assert_eq!(edge_fade_alpha(0.0, 0.0, 300.0, 200.0, 70.0), 0.0);
    let mid = edge_fade_alpha(230.0, 100.0, 300.0, 200.0, 70.0);
    assert!(mid > 0.0 && mid < 1.0);
}

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().p(px(12.)).child(
            GridBackground::new("gb-test")
                .width(px(320.))
                .height(px(180.))
                .cell_size(32.)
                .direction(GridDirection::Diagonal)
                .reveal(false)
                .freeze(Duration::from_millis(600))
                .child(div().p(px(16.)).child("Content")),
        )
    }
}

#[gpui_kit::test]
fn grid_background_renders_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_view, cx) = cx.add_window_view(|_, _| Host);
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("initial draw");
    vcx.run_until_parked();
}
