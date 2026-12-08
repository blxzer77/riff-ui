//! riff-uiux `OnboardingBrand`: step 2 of the assistant split-wizard —
//! confirm the company name and add short forms while the right-hand preview
//! reveals "Your assistant".

use std::rc::Rc;

use gpui_kit::{
    App, ElementId, FontWeight, IntoElement, ParentElement as _, Pixels, RenderOnce, SharedString,
    Styled as _, Window, div, px,
};
use riff_ui::theme::RiffTheme;

use crate::onboarding_frame::style::OnboardingLook;
use crate::onboarding_frame::{
    OnboardingBoxButton, OnboardingChipField, OnboardingFrame, OnboardingPreviewData,
    OnboardingSteps, PreviewFocus,
};
use crate::onboarding_website::brand_from_domain;

type ContinueCallback = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;

#[derive(Default)]
struct BrandState {
    initialized: bool,
    names: Vec<SharedString>,
}

/// Step 2 of assistant onboarding (`onboarding-brand`).
#[derive(IntoElement)]
pub struct OnboardingBrand {
    id: ElementId,
    domain: SharedString,
    default_names: Vec<SharedString>,
    email: SharedString,
    product: SharedString,
    step: usize,
    steps: usize,
    width: Option<Pixels>,
    height: Option<Pixels>,
    on_continue: Option<ContinueCallback>,
}

impl OnboardingBrand {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            domain: "northwind.com".into(),
            default_names: vec!["Northwind".into(), "Northwind Co.".into()],
            email: "alex@northwind.com".into(),
            product: "Lumen".into(),
            step: 2,
            steps: 4,
            width: None,
            height: None,
            on_continue: None,
        }
    }

    pub fn domain(mut self, domain: impl Into<SharedString>) -> Self {
        self.domain = domain.into();
        self
    }

    pub fn default_names(
        mut self,
        names: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.default_names = names.into_iter().map(Into::into).collect();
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

    pub fn on_continue(
        mut self,
        f: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_continue = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for OnboardingBrand {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = OnboardingLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| BrandState::default());

        let init = if self.default_names.is_empty() {
            let derived = brand_from_domain(&self.domain);
            if derived.is_empty() {
                Vec::new()
            } else {
                vec![SharedString::from(derived)]
            }
        } else {
            self.default_names.clone()
        };
        state.update(cx, |st, _| {
            if !st.initialized {
                st.initialized = true;
                st.names = init.clone();
            }
        });

        let names = state.read(cx).names.clone();
        let primary = names.first().cloned();
        let aliases: Vec<SharedString> = names.iter().skip(1).cloned().collect();
        let has_any = !names.is_empty();
        let st_remove = state.clone();
        let on_continue = self.on_continue.clone();
        let names_go = names.clone();

        let placeholder: SharedString = if has_any {
            "Add a short form".into()
        } else {
            let b = brand_from_domain(&self.domain);
            if b.is_empty() {
                "Company name".into()
            } else {
                b.into()
            }
        };

        let box_content = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.))
                    .text_color(look.faint)
                    .child(placeholder),
            )
            .child(
                OnboardingBoxButton::new(
                    SharedString::from(format!("{id_str}-add")),
                    "icons/plus.svg",
                )
                .disabled(true),
            )
            .child(
                OnboardingBoxButton::new(
                    SharedString::from(format!("{id_str}-go")),
                    "icons/arrow-right.svg",
                )
                .primary(true)
                .disabled(!has_any)
                .on_click(move |w, cx| {
                    if let Some(cb) = &on_continue {
                        cb(&names_go, w, cx);
                    }
                }),
            );

        let hint = if names.len() > 1 {
            "The first name is the one your assistant uses"
        } else {
            " "
        };

        let mut field =
            OnboardingChipField::new(SharedString::from(format!("{id_str}-field")), box_content)
                .chips(names)
                .show_marks(false)
                .hint(hint, false)
                .on_remove(move |val, _, cx| {
                    let val = val.to_owned();
                    st_remove.update(cx, |st, cx| {
                        st.names.retain(|n| n.as_ref() != val);
                        cx.notify();
                    });
                });
        if let Some(ref p) = primary {
            field = field.brand(p.clone());
        }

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
                    .child("What's your company called?"),
            )
            .child(
                div()
                    .mt(px(6.))
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(look.muted)
                    .child("Your assistant introduces itself with it. Add short forms, too."),
            )
            .child(div().w_full().mt(px(28.)).child(field));

        let mut frame = OnboardingFrame::new(self.id, step_body)
            .product(self.product)
            .email(self.email)
            .show_back(true)
            .preview(OnboardingPreviewData {
                brand: primary,
                aliases,
                domains: vec![self.domain],
                focus: PreviewFocus::Agent,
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

    use super::OnboardingBrand;

    struct Host;
    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            OnboardingBrand::new("obb-test")
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_onboarding_brand_light_and_dark(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| set_mode(mode, cx));
            let (_, vcx) = cx.add_window_view(|_, _| Host);
            vcx.refresh().unwrap();
        }
    }
}
