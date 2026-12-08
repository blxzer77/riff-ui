//! riff-uiux `OnboardingReady`: step 4 of the assistant split-wizard —
//! summary of what the assistant learned with inline `Edit` actions and an
//! activated `Live` dashboard preview.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, Styled as _, Window, div, px, svg,
};
use riff_ui::theme::RiffTheme;

use crate::onboarding_frame::style::OnboardingLook;
use crate::onboarding_frame::{
    AgentPixelMark, OnboardingFrame, OnboardingPreviewData, OnboardingSteps, PreviewFocus,
    PreviewLength, PreviewTone,
};
use crate::onboarding_website::brand_from_domain;

/// Step 4 of assistant onboarding (`onboarding-ready`).
#[derive(IntoElement)]
pub struct OnboardingReady {
    id: ElementId,
    domains: Vec<SharedString>,
    brand: Option<SharedString>,
    aliases: Vec<SharedString>,
    name: Option<SharedString>,
    tone: PreviewTone,
    length: PreviewLength,
    handover_to: Option<SharedString>,
    email: SharedString,
    product: SharedString,
    live: bool,
    step: usize,
    steps: usize,
    width: Option<Pixels>,
    height: Option<Pixels>,
}

impl OnboardingReady {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            domains: vec!["northwind.com".into()],
            brand: None,
            aliases: vec!["Northwind Co.".into()],
            name: None,
            tone: PreviewTone::Neutral,
            length: PreviewLength::Balanced,
            handover_to: Some("support@northwind.com".into()),
            email: "alex@northwind.com".into(),
            product: "Lumen".into(),
            live: true,
            step: 4,
            steps: 4,
            width: None,
            height: None,
        }
    }

    pub fn domains(mut self, domains: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.domains = domains.into_iter().map(Into::into).collect();
        self
    }

    pub fn tone(mut self, tone: PreviewTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn length(mut self, length: PreviewLength) -> Self {
        self.length = length;
        self
    }

    pub fn handover_to(mut self, email: Option<SharedString>) -> Self {
        self.handover_to = email;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }
}

impl RenderOnce for OnboardingReady {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = OnboardingLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();

        let brand = self.brand.clone().unwrap_or_else(|| {
            self.domains
                .first()
                .map(|d| SharedString::from(brand_from_domain(d)))
                .unwrap_or_else(|| "Northwind".into())
        });
        let agent_name = self
            .name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| SharedString::from(format!("{brand} Assistant")));

        let tone_lbl = match self.tone {
            PreviewTone::Friendly => "Friendly",
            PreviewTone::Neutral => "Neutral",
            PreviewTone::Formal => "Formal",
        };
        let len_lbl = match self.length {
            PreviewLength::Short => "short replies",
            PreviewLength::Balanced => "balanced replies",
            PreviewLength::Detailed => "detailed replies",
        };

        let learns_val: AnyElement = if let Some(first) = self.domains.first() {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .min_w_0()
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(first.clone()),
                )
                .when(self.domains.len() > 1, |el| {
                    el.child(
                        div()
                            .h(px(18.))
                            .px(px(6.))
                            .rounded(px(5.))
                            .bg(look.line)
                            .text_size(px(11.))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .child(format!("+{}", self.domains.len() - 1)),
                    )
                })
                .into_any_element()
        } else {
            div().child("No sources yet").into_any_element()
        };

        let name_val = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_w_0()
            .child(AgentPixelMark::new(if brand.is_empty() {
                SharedString::from("assistant")
            } else {
                brand.clone()
            }))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(agent_name.clone()),
            )
            .into_any_element();

        let handover_text = self
            .handover_to
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Nobody – it answers itself".into());

        let rows: [(&'static str, AnyElement); 4] = [
            ("Learns from", learns_val),
            ("Name", name_val),
            (
                "Voice",
                div()
                    .child(format!("{tone_lbl}, {len_lbl}"))
                    .into_any_element(),
            ),
            (
                "Hands over to",
                div().child(handover_text).into_any_element(),
            ),
        ];

        let step_body = div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .child(OnboardingSteps::new(self.step, self.steps))
            .child(
                div()
                    .text_size(px(24.))
                    .line_height(px(32.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child("Your assistant is ready"),
            )
            .child(
                div()
                    .mt(px(6.))
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(look.muted)
                    .child("Here's what it knows. You can change all of it later."),
            )
            .child(
                div()
                    .w_full()
                    .mt(px(28.))
                    .flex()
                    .flex_col()
                    .gap(px(22.))
                    .child(div().w_full().flex().flex_col().gap(px(4.)).children(
                        rows.into_iter().enumerate().map(|(idx, (lbl, val))| {
                            div()
                                .min_h(px(36.))
                                .w_full()
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .w(px(112.))
                                        .flex_none()
                                        .text_size(px(13.))
                                        .text_color(look.faint)
                                        .child(lbl),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(val),
                                )
                                .child(
                                    div()
                                        .id((SharedString::from(format!("{id_str}-edit")), idx))
                                        .h(px(26.))
                                        .px(px(8.))
                                        .rounded(px(6.))
                                        .flex()
                                        .items_center()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.faint)
                                        .hover(|s| s.bg(look.line).text_color(look.ink))
                                        .cursor(CursorStyle::PointingHand)
                                        .child("Edit"),
                                )
                        }),
                    ))
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_str}-finish")))
                            .h(px(36.))
                            .px(px(14.))
                            .rounded(px(8.))
                            .bg(look.dark)
                            .text_color(look.on_dark)
                            .cursor(CursorStyle::PointingHand)
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.))
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .child("Open dashboard")
                            .child(
                                svg()
                                    .path("icons/arrow-right.svg")
                                    .size(px(14.))
                                    .text_color(look.on_dark),
                            ),
                    ),
            );

        let mut frame = OnboardingFrame::new(self.id, step_body)
            .product(self.product)
            .email(self.email)
            .show_back(true)
            .preview(OnboardingPreviewData {
                brand: Some(brand),
                aliases: self.aliases,
                domains: self.domains,
                agent_name: Some(agent_name),
                tone: self.tone,
                length: self.length,
                handover_to: self.handover_to,
                live: self.live,
                focus: PreviewFocus::Top,
                ..Default::default()
            });
        if let Some(w) = self.width {
            frame = frame.width(w);
        }
        if let Some(h) = self.height {
            frame = frame.height(h);
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, px};
    use riff_ui::theme::{ThemeMode, set_mode};

    use super::OnboardingReady;

    struct Host;
    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            OnboardingReady::new("obr-test")
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_onboarding_ready_light_and_dark(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| set_mode(mode, cx));
            let (_, vcx) = cx.add_window_view(|_, _| Host);
            vcx.refresh().unwrap();
        }
    }
}
