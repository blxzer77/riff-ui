use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};
use riff_ui::theme::{ThemeMode, set_mode};

use super::{
    OnboardingBoxButton, OnboardingChipField, OnboardingFrame, OnboardingPreviewData,
    OnboardingSteps, PreviewFocus, PreviewLength, PreviewTone, agent_mark_cells,
};

struct Host {
    live: bool,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        OnboardingFrame::new(
            "ob-test",
            div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .child(OnboardingSteps::new(1, 4))
                .child(
                    OnboardingChipField::new(
                        "domains",
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child("northwind.com")
                            .child(
                                OnboardingBoxButton::new("go", "icons/arrow-right.svg")
                                    .primary(true),
                            ),
                    )
                    .chips(vec!["northwind.com".into(), "docs.northwind.com".into()])
                    .hint("Press Enter to add another domain", false),
                ),
        )
        .preview(OnboardingPreviewData {
            brand: Some("Northwind".into()),
            aliases: vec!["NW".into()],
            domains: vec!["northwind.com".into()],
            pending: None,
            tone: PreviewTone::Friendly,
            length: PreviewLength::Balanced,
            agent_name: None,
            handover_to: Some("support@northwind.com".into()),
            live: self.live,
            focus: PreviewFocus::Top,
        })
        .width(px(1180.))
        .height(px(740.))
    }
}

#[test]
fn agent_mark_is_symmetric_with_at_least_five_lit_pixels() {
    for id in ["Northwind", "Acme", "assistant", "Lumen"] {
        let cells = agent_mark_cells(id, false);
        assert_eq!(cells[0], cells[2]);
        assert_eq!(cells[3], cells[5]);
        assert_eq!(cells[6], cells[8]);
        assert!(cells.into_iter().filter(|b| *b).count() >= 5);
    }
    assert_eq!(agent_mark_cells("any", true), [true; 9]);
}

#[gpui_kit::test]
fn renders_onboarding_frame_light_and_dark(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| set_mode(mode, cx));
        for live in [false, true] {
            let (_view, vcx) = cx.add_window_view(|_, _| Host { live });
            vcx.run_until_parked();
        }
    }
}
