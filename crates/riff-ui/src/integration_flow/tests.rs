use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};

use crate::theme::{ThemeMode, set_mode};

use super::style::{
    ASPECT_H_OVER_W, BLOBS, evaluate_cycle, item_index_for_slot, sample_blob_falloff,
};
use super::{
    BadgeGraphic, DEFAULT_LABEL, IntegrationFlow, IntegrationFlowIcon, IntegrationFlowItem,
    IntegrationFlowPin, default_items, rasterize_badge_graphic, rasterize_blobs,
};

#[test]
fn slot_mapping_centers_slack_at_initial_step_and_rotates() {
    let items = default_items();
    assert_eq!(items.len(), 5);

    // At step 0: phase 1=Okta, 2=Snowflake, 3=Slack (center), 4=ClickUp, 5=Zendesk
    assert_eq!(items[item_index_for_slot(1, 0, 5)].name.as_ref(), "Okta");
    assert_eq!(
        items[item_index_for_slot(2, 0, 5)].name.as_ref(),
        "Snowflake"
    );
    assert_eq!(items[item_index_for_slot(3, 0, 5)].name.as_ref(), "Slack");
    assert_eq!(items[item_index_for_slot(4, 0, 5)].name.as_ref(), "ClickUp");
    assert_eq!(items[item_index_for_slot(5, 0, 5)].name.as_ref(), "Zendesk");

    // Step 1 advances Snowflake into center (phase 3)
    assert_eq!(
        items[item_index_for_slot(3, 1, 5)].name.as_ref(),
        "Snowflake"
    );
    assert_eq!(items[item_index_for_slot(4, 1, 5)].name.as_ref(), "Slack");
}

#[test]
fn cycle_timeline_matches_initial_rest_beam_and_rotation_phases() {
    let rest = evaluate_cycle(0.0, false, true);
    assert_eq!(rest.step, 0);
    assert_eq!(rest.rotate_u, 0.0);
    assert_eq!(rest.pill_charge, 0.0);
    assert_eq!(rest.beam_u, None);
    assert!(!rest.static_beam);
    assert_eq!(rest.hub_charge, 0.0);

    // Charging out at 700 + 300 = 1000ms
    let charge = evaluate_cycle(1000.0, false, false);
    assert!(charge.pill_charge > 0.5);
    assert_eq!(charge.beam_u, None);

    // Beam sweeping & hub charging at 700 + 620 + 600 = 1920ms
    let beam = evaluate_cycle(1920.0, false, false);
    assert!(beam.beam_u.is_some());
    assert!(beam.hub_charge > 0.3);

    // Rotating midpoint at 700 + 620 + 1100 + 450 = 2870ms
    let rot = evaluate_cycle(2870.0, false, false);
    assert_eq!(rot.step, 0);
    assert!((rot.rotate_u - 0.5).abs() < 0.05);

    // Post-rotation pause at 700 + 620 + 1100 + 900 + 200 = 3520ms
    let pause = evaluate_cycle(3520.0, false, false);
    assert_eq!(pause.step, 1);
    assert_eq!(pause.rotate_u, 0.0);
    assert_eq!(pause.beam_u, None);

    // Reduced motion shows static resting beam
    let reduced = evaluate_cycle(2000.0, true, false);
    assert_eq!(reduced.step, 0);
    assert!(reduced.static_beam);
    assert_eq!(reduced.beam_u, None);
}

#[test]
fn blob_falloff_table_and_rasterizer_work_in_light_and_dark() {
    assert_eq!(BLOBS.len(), 14);
    assert_eq!(BLOBS.iter().filter(|b| b.hide_in_dark).count(), 1);
    assert!((sample_blob_falloff(0.0) - 1.0).abs() < 1e-6);
    assert!((sample_blob_falloff(0.5) - 0.403).abs() < 1e-4);
    assert_eq!(sample_blob_falloff(1.0), 0.0);

    assert!(rasterize_blobs(false, 0.0).is_some());
    assert!(rasterize_blobs(true, 0.0).is_some());
}

#[test]
fn every_badge_graphic_rasterizes_cleanly() {
    assert!(rasterize_badge_graphic(BadgeGraphic::Hub, false, 64).is_some());
    assert!(rasterize_badge_graphic(BadgeGraphic::Hub, true, 64).is_some());

    let icons = [
        IntegrationFlowIcon::Okta,
        IntegrationFlowIcon::Snowflake,
        IntegrationFlowIcon::Slack,
        IntegrationFlowIcon::ClickUp,
        IntegrationFlowIcon::Zendesk,
        IntegrationFlowIcon::GitHub,
        IntegrationFlowIcon::Notion,
        IntegrationFlowIcon::HubSpot,
        IntegrationFlowIcon::Stripe,
        IntegrationFlowIcon::Linear,
    ];
    for icon in icons {
        assert_eq!(IntegrationFlowIcon::from_id(icon.id()), Some(icon));
        for dark in [false, true] {
            for ghost in [false, true] {
                let img = rasterize_badge_graphic(
                    BadgeGraphic::Brand {
                        icon,
                        mono: icon.default_mono(),
                        ghost,
                    },
                    dark,
                    64,
                );
                assert!(
                    img.is_some(),
                    "failed for {icon:?} dark={dark} ghost={ghost}"
                );
            }
        }
    }
}

#[gpui_kit::test]
fn renders_frozen_default_with_stage_aspect_and_label(cx: &mut TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(720.))
                .child(
                    IntegrationFlow::new("if-test")
                        .w(px(720.))
                        .pin(IntegrationFlowPin {
                            freeze: Some(Duration::ZERO),
                        }),
                )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");
    let bounds = vcx.update(|w, _| w.find_by_label(DEFAULT_LABEL).bounds());
    assert!((bounds.size.width.as_f32() - 720.0).abs() < 1.5);
    assert!((bounds.size.height.as_f32() - 720.0 * ASPECT_H_OVER_W).abs() < 2.0);
}

#[gpui_kit::test]
fn renders_custom_items_and_compact_width_in_dark_mode(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| set_mode(ThemeMode::Dark, cx));

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let items = vec![
                IntegrationFlowItem::new("GitHub", IntegrationFlowIcon::GitHub).mono(true),
                IntegrationFlowItem::new("Notion", IntegrationFlowIcon::Notion).mono(true),
                IntegrationFlowItem::new("HubSpot", IntegrationFlowIcon::HubSpot),
                IntegrationFlowItem::new("Stripe", IntegrationFlowIcon::Stripe),
                IntegrationFlowItem::new("Linear", IntegrationFlowIcon::Linear).title("Webhook"),
            ];
            div().w(px(440.)).child(
                IntegrationFlow::new("if-custom")
                    .items(items)
                    .label("Custom integration flow")
                    .w(px(440.))
                    .pin(IntegrationFlowPin {
                        freeze: Some(Duration::from_millis(1920)),
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");
    let bounds = vcx.update(|w, _| w.find_by_label("Custom integration flow").bounds());
    assert!((bounds.size.width.as_f32() - 440.0).abs() < 1.5);
    assert!((bounds.size.height.as_f32() - 440.0 * ASPECT_H_OVER_W).abs() < 2.0);
}
