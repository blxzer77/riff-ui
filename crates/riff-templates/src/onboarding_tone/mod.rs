//! riff-uiux `OnboardingTone`: step 3 of the assistant split-wizard —
//! assistant name, tone, reply length, and human handover toggle + email,
//! reflected live in the right-hand Test chat preview.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::theme::RiffTheme;

use crate::onboarding_frame::style::OnboardingLook;
use crate::onboarding_frame::{
    OnboardingFrame, OnboardingPreviewData, OnboardingSteps, PreviewFocus, PreviewLength,
    PreviewTone,
};
use crate::onboarding_website::brand_from_domain;

#[derive(Default)]
struct ToneState {
    initialized: bool,
    name: SharedString,
    tone: PreviewTone,
    length: PreviewLength,
    handover: bool,
    handover_email: SharedString,
}

/// Step 3 of assistant onboarding (`onboarding-tone`).
#[derive(IntoElement)]
pub struct OnboardingTone {
    id: ElementId,
    domain: SharedString,
    brand: Option<SharedString>,
    aliases: Vec<SharedString>,
    default_name: Option<SharedString>,
    default_tone: PreviewTone,
    default_length: PreviewLength,
    default_handover: bool,
    default_email: Option<SharedString>,
    email: SharedString,
    product: SharedString,
    step: usize,
    steps: usize,
    width: Option<Pixels>,
    height: Option<Pixels>,
}

impl OnboardingTone {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            domain: "northwind.com".into(),
            brand: None,
            aliases: vec!["Northwind Co.".into()],
            default_name: None,
            default_tone: PreviewTone::Neutral,
            default_length: PreviewLength::Balanced,
            default_handover: true,
            default_email: None,
            email: "alex@northwind.com".into(),
            product: "Lumen".into(),
            step: 3,
            steps: 4,
            width: None,
            height: None,
        }
    }

    pub fn domain(mut self, domain: impl Into<SharedString>) -> Self {
        self.domain = domain.into();
        self
    }

    pub fn default_tone(mut self, tone: PreviewTone) -> Self {
        self.default_tone = tone;
        self
    }

    pub fn default_length(mut self, length: PreviewLength) -> Self {
        self.default_length = length;
        self
    }

    pub fn default_handover(mut self, handover: bool) -> Self {
        self.default_handover = handover;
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

impl RenderOnce for OnboardingTone {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = OnboardingLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ToneState::default());

        let brand = self
            .brand
            .clone()
            .unwrap_or_else(|| SharedString::from(brand_from_domain(&self.domain)));
        let init_name = self
            .default_name
            .clone()
            .unwrap_or_else(|| SharedString::from(format!("{brand} Assistant")));
        let init_email = self
            .default_email
            .clone()
            .unwrap_or_else(|| SharedString::from(format!("support@{}", self.domain)));
        let init_tone = self.default_tone;
        let init_len = self.default_length;
        let init_hand = self.default_handover;

        state.update(cx, |st, _| {
            if !st.initialized {
                st.initialized = true;
                st.name = init_name.clone();
                st.tone = init_tone;
                st.length = init_len;
                st.handover = init_hand;
                st.handover_email = init_email.clone();
            }
        });

        let snap = state.read(cx);
        let name = snap.name.clone();
        let tone = snap.tone;
        let length = snap.length;
        let handover = snap.handover;
        let handover_email = snap.handover_email.clone();

        type PickFn = std::rc::Rc<dyn Fn(usize, &mut App)>;
        let render_seg = |group_key: &str, options: &[(&'static str, bool)], on_pick: PickFn| {
            div()
                .w_full()
                .p(px(2.))
                .rounded(px(8.))
                .bg(look.line)
                .flex()
                .gap(px(2.))
                .children(options.iter().enumerate().map(|(idx, (lbl, active))| {
                    let cb = on_pick.clone();
                    let active = *active;
                    div()
                        .id((SharedString::from(format!("{id_str}-{group_key}")), idx))
                        .flex_1()
                        .h(px(30.))
                        .px(px(10.))
                        .rounded(px(6.))
                        .when(active, |s| {
                            s.bg(look.card)
                                .shadow(look.shadow.clone())
                                .text_color(look.ink)
                        })
                        .when(!active, |s| {
                            s.text_color(look.muted).hover(|h| h.text_color(look.ink))
                        })
                        .cursor(CursorStyle::PointingHand)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .on_click(move |_, _, cx| cb(idx, cx))
                        .child(*lbl)
                }))
        };

        let st_tone = state.clone();
        let tone_seg = render_seg(
            "tone",
            &[
                ("Friendly", tone == PreviewTone::Friendly),
                ("Neutral", tone == PreviewTone::Neutral),
                ("Formal", tone == PreviewTone::Formal),
            ],
            std::rc::Rc::new(move |idx, cx| {
                let next = match idx {
                    0 => PreviewTone::Friendly,
                    1 => PreviewTone::Neutral,
                    _ => PreviewTone::Formal,
                };
                st_tone.update(cx, |s, cx| {
                    s.tone = next;
                    cx.notify();
                });
            }),
        );

        let st_len = state.clone();
        let len_seg = render_seg(
            "len",
            &[
                ("Short", length == PreviewLength::Short),
                ("Balanced", length == PreviewLength::Balanced),
                ("Detailed", length == PreviewLength::Detailed),
            ],
            std::rc::Rc::new(move |idx, cx| {
                let next = match idx {
                    0 => PreviewLength::Short,
                    1 => PreviewLength::Balanced,
                    _ => PreviewLength::Detailed,
                };
                st_len.update(cx, |s, cx| {
                    s.length = next;
                    cx.notify();
                });
            }),
        );

        let st_hand = state.clone();
        let thumb_bg: gpui_kit::Hsla = if handover && look.is_dark {
            gpui_kit::Rgba {
                r: 17. / 255.,
                g: 17. / 255.,
                b: 17. / 255.,
                a: 1.,
            }
            .into()
        } else {
            gpui_kit::Rgba {
                r: 1.,
                g: 1.,
                b: 1.,
                a: 1.,
            }
            .into()
        };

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
                    .child("How should your assistant sound?"),
            )
            .child(
                div()
                    .mt(px(6.))
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(look.muted)
                    .child("Give it a name, a voice and someone to ask."),
            )
            .child(
                div()
                    .w_full()
                    .mt(px(28.))
                    .flex()
                    .flex_col()
                    .gap(px(18.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child("Name"),
                            )
                            .child(
                                div()
                                    .h(px(36.))
                                    .px(px(12.))
                                    .rounded(px(8.))
                                    .bg(look.card)
                                    .shadow(look.shadow.clone())
                                    .flex()
                                    .items_center()
                                    .text_size(px(13.))
                                    .text_color(look.ink)
                                    .child(name.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child("Tone"),
                            )
                            .child(tone_seg),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child("Reply length"),
                            )
                            .child(len_seg),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(16.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(look.ink)
                                                    .child("Hand over to a person"),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.))
                                                    .line_height(px(16.))
                                                    .text_color(look.faint)
                                                    .child("When it can't answer for sure"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("{id_str}-hand-sw")))
                                            .relative()
                                            .w(px(32.))
                                            .h(px(20.))
                                            .flex_none()
                                            .rounded(px(10.))
                                            .bg(if handover { look.dark } else { look.line })
                                            .cursor(CursorStyle::PointingHand)
                                            .on_click(move |_, _, cx| {
                                                st_hand.update(cx, |s, cx| {
                                                    s.handover = !s.handover;
                                                    cx.notify();
                                                });
                                            })
                                            .child(
                                                div()
                                                    .absolute()
                                                    .top(px(2.))
                                                    .left(if handover { px(14.) } else { px(2.) })
                                                    .size(px(16.))
                                                    .rounded(px(999.))
                                                    .bg(thumb_bg),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .h(px(36.))
                                    .px(px(12.))
                                    .rounded(px(8.))
                                    .bg(look.card)
                                    .shadow(look.shadow.clone())
                                    .when(!handover, |s| s.opacity(0.45))
                                    .flex()
                                    .items_center()
                                    .text_size(px(13.))
                                    .text_color(look.ink)
                                    .child(handover_email.clone()),
                            ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_str}-go")))
                            .mt(px(4.))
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
                            .child("Continue")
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
                domains: vec![self.domain],
                agent_name: Some(name),
                tone,
                length,
                handover_to: handover.then_some(handover_email),
                focus: PreviewFocus::Chat,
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

    use super::OnboardingTone;

    struct Host;
    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            OnboardingTone::new("obt-test")
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_onboarding_tone_light_and_dark(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| set_mode(mode, cx));
            let (_, vcx) = cx.add_window_view(|_, _| Host);
            vcx.refresh().unwrap();
        }
    }
}
