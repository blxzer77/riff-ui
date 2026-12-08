//! riff-uiux `OnboardingWebsite`: step 1 of the assistant split-wizard —
//! enter one or more websites while the right-hand ghosted dashboard preview
//! populates its Knowledge table.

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

type ContinueCallback = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;

/// Derives a display brand name from a domain (`northwind.com` -> `Northwind`).
pub fn brand_from_domain(domain: &str) -> String {
    let host = domain
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .split('/')
        .next()
        .unwrap_or("");
    let stem = host.split('.').next().unwrap_or(host);
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

#[derive(Default)]
struct WebsiteState {
    initialized: bool,
    domains: Vec<SharedString>,
}

/// Step 1 of assistant onboarding (`onboarding-website`).
#[derive(IntoElement)]
pub struct OnboardingWebsite {
    id: ElementId,
    default_domains: Vec<SharedString>,
    email: SharedString,
    product: SharedString,
    step: usize,
    steps: usize,
    width: Option<Pixels>,
    height: Option<Pixels>,
    on_continue: Option<ContinueCallback>,
}

impl OnboardingWebsite {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            default_domains: vec!["northwind.com".into()],
            email: "alex@northwind.com".into(),
            product: "Lumen".into(),
            step: 1,
            steps: 4,
            width: None,
            height: None,
            on_continue: None,
        }
    }

    pub fn default_domains(
        mut self,
        domains: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.default_domains = domains.into_iter().map(Into::into).collect();
        self
    }

    pub fn email(mut self, email: impl Into<SharedString>) -> Self {
        self.email = email.into();
        self
    }

    pub fn product(mut self, product: impl Into<SharedString>) -> Self {
        self.product = product.into();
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

impl RenderOnce for OnboardingWebsite {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = OnboardingLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| WebsiteState::default());

        let init = self.default_domains.clone();
        state.update(cx, |st, _| {
            if !st.initialized {
                st.initialized = true;
                st.domains = init.clone();
            }
        });

        let domains = state.read(cx).domains.clone();
        let brand = domains
            .first()
            .map(|d| SharedString::from(brand_from_domain(d)))
            .filter(|b| !b.is_empty());
        let has_any = !domains.is_empty();
        let st_remove = state.clone();
        let on_continue = self.on_continue.clone();
        let domains_go = domains.clone();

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
                    .child(if has_any {
                        "Add another website"
                    } else {
                        "yourcompany.com"
                    }),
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
                        cb(&domains_go, w, cx);
                    }
                }),
            );

        let mut field =
            OnboardingChipField::new(SharedString::from(format!("{id_str}-field")), box_content)
                .chips(domains.clone())
                .show_marks(true)
                .hint(
                    if has_any {
                        "Press Enter to add another, or continue"
                    } else {
                        "We'll crawl your public pages – nothing is published"
                    },
                    false,
                )
                .on_remove(move |val, _, cx| {
                    let val = val.to_owned();
                    st_remove.update(cx, |st, cx| {
                        st.domains.retain(|d| d.as_ref() != val);
                        cx.notify();
                    });
                });
        if let Some(ref b) = brand {
            field = field.brand(b.clone());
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
                    .child("What's your website?"),
            )
            .child(
                div()
                    .mt(px(6.))
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(look.muted)
                    .child(
                        "Your assistant reads it so it knows what you do. Add more if you like.",
                    ),
            )
            .child(div().w_full().mt(px(28.)).child(field));

        let mut frame = OnboardingFrame::new(self.id, step_body)
            .product(self.product)
            .email(self.email)
            .preview(OnboardingPreviewData {
                brand,
                domains,
                focus: PreviewFocus::Table,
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

    use super::{OnboardingWebsite, brand_from_domain};

    #[test]
    fn brand_from_domain_extracts_capitalized_host() {
        assert_eq!(brand_from_domain("northwind.com"), "Northwind");
        assert_eq!(brand_from_domain("https://www.acme.io/docs"), "Acme");
    }

    struct Host;
    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            OnboardingWebsite::new("obw-test")
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_onboarding_website_light_and_dark(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| set_mode(mode, cx));
            let (_, vcx) = cx.add_window_view(|_, _| Host);
            vcx.refresh().unwrap();
        }
    }
}
