use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, Window, div, px,
};
use swash::zeno::PathData as _;

use super::*;

#[test]
fn default_logos_and_tile_layouts_match_spec() {
    let logos = default_logos();
    assert_eq!(logos.len(), 22);
    assert_eq!(logos[0].name.as_ref(), "Notion");
    assert_eq!(logos[0].color, None);
    assert_eq!(logos[10].name.as_ref(), "Slack");
    assert!(logos[10].color.is_some());
    assert!(logos[10].dark_color.is_some());
    assert_eq!(logos[21].name.as_ref(), "Calendly");

    for logo in &logos {
        assert!(
            logo.path.as_ref().commands().next().is_some(),
            "logo {} path failed to parse",
            logo.name
        );
    }

    for (cols, grid_w, outer) in [
        (IntegrationGridColumns::Five, 880.0, 10usize),
        (IntegrationGridColumns::Seven, 1200.0, 16usize),
        (IntegrationGridColumns::Nine, 1520.0, 22usize),
    ] {
        assert_eq!(cols.grid_width(), grid_w);
        assert_eq!(cols.outer_slots(), outer);
        let tiles = compute_tiles(cols);
        assert_eq!(tiles.len(), outer + 1);
        let centers: Vec<_> = tiles.iter().filter(|t| t.is_center).collect();
        assert_eq!(centers.len(), 1);
        assert!((centers[0].x - grid_w * 0.5).abs() < 1e-4);
        assert!((centers[0].y - MID_Y).abs() < 1e-4);
        assert!(centers[0].dist.abs() < 1e-5);
    }
}

#[test]
fn radial_fade_and_rasterizers_work() {
    let light = GridLook::resolve(&RiffTheme::new(crate::theme::ThemeMode::Light));
    let near = light.outer_fill(1.0, 0.0);
    let far = light.outer_fill(5.0, 0.0);
    let hovered = light.outer_fill(5.0, 1.0);
    assert!(near.a > far.a);
    assert!((far.a - 0.22).abs() < 1e-4);
    assert!((hovered.a - 1.0).abs() < 1e-4);

    assert!(rasterize_product_mark(light.ink, light.center_bg, 68).is_some());
    let logos = default_logos();
    assert!(rasterize_logo(logos[1].path.as_ref(), light.ink, 52).is_some());
}

#[gpui_kit::test]
fn renders_accessible_label_and_tracks_tile_hover(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().p(px(16.)).child(
                IntegrationGrid::new("ig-test")
                    .columns(IntegrationGridColumns::Five)
                    .width(px(440.))
                    .pin(IntegrationGridPin {
                        freeze: Some(Duration::ZERO),
                        ..Default::default()
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");

    let root_label = vcx.update(|w, _| {
        w.find_all_by_role(Role::Image)
            .into_iter()
            .find_map(|el| el.label().map(str::to_owned))
            .expect("image root")
    });
    assert!(root_label.starts_with("Integrates with Notion, Stripe, Figma"));
    assert!(root_label.contains("Airtable"));
    assert!(!root_label.contains("Slack"));

    assert_eq!(LAST_HOVERED.get(), None);
    let stripe_b = vcx.update(|w, _| w.find_by_label("Stripe").bounds());
    vcx.simulate_mouse_move(stripe_b.center(), None, Modifiers::none());
    vcx.refresh().expect("after hover");
    assert_eq!(LAST_HOVERED.get(), Some(1));
}
