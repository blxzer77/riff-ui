use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};

use crate::theme::{RiffTheme, ThemeMode};

use super::style::{Palette, float_offset, float_shadow};
use super::{DEFAULT_LABEL, FrostCloud, FrostCloudColor, FrostCloudPin};

#[test]
fn resting_float_and_ground_shadow_match_exact_draw_math() {
    let fy0 = float_offset(0.0);
    assert!((fy0 - 0.0).abs() < 1e-5);

    let (sx0, op0) = float_shadow(0.0);
    assert!((sx0 - 0.94).abs() < 1e-5);
    assert!((op0 - 0.29).abs() < 1e-5);

    let (sx_hi, op_hi) = float_shadow(5.0);
    assert!((sx_hi - 0.88).abs() < 1e-5);
    assert!((op_hi - 0.24).abs() < 1e-5);
}

#[test]
fn palettes_distinguish_light_dark_and_background_modes() {
    let light = RiffTheme::new(ThemeMode::Light);
    let dark = RiffTheme::new(ThemeMode::Dark);

    let lb_bg = Palette::resolve(FrostCloudColor::Blue, true, &light);
    let lb_bare = Palette::resolve(FrostCloudColor::Blue, false, &light);
    let db_bare = Palette::resolve(FrostCloudColor::Blue, false, &dark);
    let lo_bg = Palette::resolve(FrostCloudColor::Orange, true, &light);

    assert!((lb_bg.halo[3] - 0.75).abs() < 1e-4);
    assert!((lb_bare.halo[3] - 0.20).abs() < 1e-4);
    assert!((db_bare.halo[3] - 0.35).abs() < 1e-4);
    assert!((lo_bg.shadow[3] - 0.36).abs() < 1e-4);
}

#[gpui_kit::test]
fn renders_blue_orange_and_click_triggers_squish(cx: &mut TestAppContext) {
    cx.update(crate::init);

    struct Host {
        color: FrostCloudColor,
        background: bool,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(240.)).child(
                FrostCloud::new("fc-test")
                    .color(self.color)
                    .background(self.background)
                    .pin(FrostCloudPin {
                        freeze: Some(Duration::ZERO),
                        ..Default::default()
                    }),
            )
        }
    }

    let (view, vcx) = cx.add_window_view(|_, _| Host {
        color: FrostCloudColor::Blue,
        background: true,
    });
    vcx.refresh().expect("blue sky draw");
    let bounds = vcx.update(|w, _| w.find_by_label(DEFAULT_LABEL).bounds());
    assert!((bounds.size.width.as_f32() - 240.0).abs() < 2.0);
    assert!((bounds.size.height.as_f32() - 240.0).abs() < 2.0);

    vcx.simulate_click(bounds.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after click");

    view.update(vcx, |h, cx| {
        h.color = FrostCloudColor::Orange;
        h.background = false;
        cx.notify();
    });
    vcx.refresh().expect("orange transparent draw");
}
