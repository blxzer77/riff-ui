//! Shared split-wizard frame (`.ui-obw`) for the progressive onboarding
//! screens (`onboarding-website`, `onboarding-brand`, `onboarding-tone`,
//! `onboarding-ready`).

pub mod style;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, linear_color_stop, linear_gradient, px, relative, svg,
};
use riff_ui::theme::RiffTheme;

use style::OnboardingLook;

/// Tone setting shown in the live dashboard preview.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PreviewTone {
    Friendly,
    #[default]
    Neutral,
    Formal,
}

/// Reply length setting shown in the live dashboard preview.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PreviewLength {
    Short,
    #[default]
    Balanced,
    Detailed,
}

/// Which section the right-hand preview glides to focus on.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PreviewFocus {
    #[default]
    Top,
    Agent,
    Table,
    Chat,
}

/// Data reflected live in [`OnboardingPreview`].
#[derive(Clone, Debug, Default)]
pub struct OnboardingPreviewData {
    pub brand: Option<SharedString>,
    pub aliases: Vec<SharedString>,
    pub domains: Vec<SharedString>,
    pub pending: Option<SharedString>,
    pub tone: PreviewTone,
    pub length: PreviewLength,
    pub agent_name: Option<SharedString>,
    pub handover_to: Option<SharedString>,
    pub live: bool,
    pub focus: PreviewFocus,
}

/// Deterministic 3×3 symmetric pixel pattern matching upstream `w(id)`.
pub fn agent_mark_cells(id: &str, full: bool) -> [bool; 9] {
    if full {
        return [true; 9];
    }
    let mut t: u32 = 0;
    for ch in id.encode_utf16() {
        t = t.wrapping_mul(31).wrapping_add(u32::from(ch));
    }
    for e in 0..64u32 {
        let n = (t >> (e % 26)) & 63;
        let mut r = [false; 9];
        let mut count = 0;
        for row in 0..3 {
            let side = ((n >> (row * 2)) & 1) != 0;
            let mid = ((n >> (row * 2 + 1)) & 1) != 0;
            r[row * 3] = side;
            r[row * 3 + 1] = mid;
            r[row * 3 + 2] = side;
            count += usize::from(side) * 2 + usize::from(mid);
        }
        if count >= 5 {
            return r;
        }
        t = t.wrapping_mul(1_103_515_245).wrapping_add(12_345);
    }
    [true, false, true, false, true, false, true, false, true]
}

/// 3×3 symmetric pixel mark (`16×16`) identifying the assistant.
#[derive(IntoElement)]
pub struct AgentPixelMark {
    id: SharedString,
    full: bool,
}

impl AgentPixelMark {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            full: false,
        }
    }

    pub fn full() -> Self {
        Self {
            id: "user".into(),
            full: true,
        }
    }
}

impl RenderOnce for AgentPixelMark {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = OnboardingLook::from_theme(RiffTheme::global(cx));
        let cells = agent_mark_cells(&self.id, self.full);
        let fill = if self.full { look.ink } else { look.mark };
        div()
            .size(px(16.))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(1.5))
            .children((0..3).map(|row| {
                div()
                    .flex()
                    .flex_row()
                    .gap(px(1.5))
                    .children((0..3).map(|col| {
                        let on = cells[row * 3 + col];
                        div()
                            .size(px(3.))
                            .rounded(px(0.75))
                            .when(on, |s| s.bg(fill))
                    }))
            }))
    }
}

/// Small dark square initial mark (`.ui-obw-mono`).
pub fn mono_mark(name: &str, size: f32, look: &OnboardingLook) -> AnyElement {
    let ch = name
        .trim()
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_owned());
    div()
        .size(px(size))
        .flex_none()
        .rounded(px(4.))
        .bg(look.dark)
        .text_color(look.on_dark)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px((size * 0.62).max(9.)))
        .font_weight(FontWeight::MEDIUM)
        .child(ch)
        .into_any_element()
}

/// Step progress dashes (`16×3px`, `gap: 4px`).
#[derive(IntoElement)]
pub struct OnboardingSteps {
    step: usize,
    steps: usize,
}

impl OnboardingSteps {
    pub fn new(step: usize, steps: usize) -> Self {
        Self { step, steps }
    }
}

impl RenderOnce for OnboardingSteps {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = OnboardingLook::from_theme(RiffTheme::global(cx));
        div()
            .mb(px(20.))
            .flex()
            .items_center()
            .gap(px(4.))
            .children((0..self.steps).map(|idx| {
                div()
                    .w(px(16.))
                    .h(px(3.))
                    .rounded(px(2.))
                    .bg(if idx < self.step {
                        look.dark
                    } else {
                        look.line
                    })
            }))
    }
}

/// Glowing rounded input box + removable chip list + polite hint line.
type RemoveChipCallback = Rc<dyn Fn(&str, &mut Window, &mut App)>;
type FrameActionCallback = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct OnboardingChipField {
    id: ElementId,
    chips: Vec<SharedString>,
    brand: Option<SharedString>,
    show_marks: bool,
    hint: Option<SharedString>,
    is_error: bool,
    box_content: AnyElement,
    on_remove: Option<RemoveChipCallback>,
}

impl OnboardingChipField {
    pub fn new(id: impl Into<ElementId>, box_content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            chips: Vec::new(),
            brand: None,
            show_marks: true,
            hint: None,
            is_error: false,
            box_content: box_content.into_any_element(),
            on_remove: None,
        }
    }

    pub fn chips(mut self, chips: Vec<SharedString>) -> Self {
        self.chips = chips;
        self
    }

    pub fn brand(mut self, brand: impl Into<SharedString>) -> Self {
        self.brand = Some(brand.into());
        self
    }

    pub fn show_marks(mut self, show: bool) -> Self {
        self.show_marks = show;
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>, is_error: bool) -> Self {
        self.hint = Some(hint.into());
        self.is_error = is_error;
        self
    }

    pub fn on_remove(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for OnboardingChipField {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = OnboardingLook::from_theme(RiffTheme::global(cx));
        let mut glow_l = look.blue;
        glow_l.a = if look.is_dark { 0.14 } else { 0.20 };
        let mut glow_r = look.pink;
        glow_r.a = if look.is_dark { 0.12 } else { 0.18 };
        let id_str = self.id.to_string();
        let on_remove = self.on_remove;

        div()
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .relative()
                    .w_full()
                    .child(
                        div()
                            .absolute()
                            .inset(px(-6.))
                            .rounded(px(20.))
                            .bg(linear_gradient(
                                90.,
                                linear_color_stop(glow_l, 0.0),
                                linear_color_stop(glow_r, 1.0),
                            )),
                    )
                    .child(
                        div()
                            .relative()
                            .h(px(44.))
                            .w_full()
                            .pl(px(14.))
                            .pr(px(8.))
                            .rounded(px(12.))
                            .bg(look.card)
                            .shadow(look.shadow.clone())
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(self.box_content),
                    ),
            )
            .child(
                div()
                    .mt(px(10.))
                    .min_h(px(26.))
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(px(6.))
                    .children(self.chips.into_iter().enumerate().map(|(idx, chip)| {
                        let cb = on_remove.clone();
                        let val = chip.clone();
                        let mark_name = if idx == 0 {
                            self.brand.as_deref().unwrap_or(chip.as_ref())
                        } else {
                            chip.as_ref()
                        };
                        div()
                            .h(px(26.))
                            .pl(if self.show_marks { px(6.) } else { px(9.) })
                            .pr(px(4.))
                            .rounded(px(7.))
                            .bg(look.card)
                            .shadow(look.shadow.clone())
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .when(self.show_marks, |el| {
                                el.child(mono_mark(mark_name, 16., &look))
                            })
                            .child(chip)
                            .child(
                                div()
                                    .id((SharedString::from(format!("{id_str}-rm")), idx))
                                    .size(px(18.))
                                    .rounded(px(4.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(look.faint)
                                    .hover(|s| s.bg(look.line).text_color(look.ink))
                                    .cursor(CursorStyle::PointingHand)
                                    .when_some(cb, |el, cb| {
                                        el.on_click(move |_, window, cx| cb(&val, window, cx))
                                    })
                                    .child(
                                        svg()
                                            .path("icons/x.svg")
                                            .size(px(11.))
                                            .text_color(look.faint),
                                    ),
                            )
                    })),
            )
            .when_some(self.hint, |el, hint| {
                el.child(
                    div()
                        .mt(px(10.))
                        .w_full()
                        .flex()
                        .justify_center()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(if self.is_error { look.red } else { look.faint })
                        .child(hint),
                )
            })
    }
}

/// Square `28×28` action button inside [`OnboardingChipField`] (`+` or `→`).
#[derive(IntoElement)]
pub struct OnboardingBoxButton {
    id: ElementId,
    icon: SharedString,
    primary: bool,
    disabled: bool,
    on_click: Option<FrameActionCallback>,
}

impl OnboardingBoxButton {
    pub fn new(id: impl Into<ElementId>, icon: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon: icon.into(),
            primary: false,
            disabled: false,
            on_click: None,
        }
    }

    pub fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for OnboardingBoxButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = OnboardingLook::from_theme(RiffTheme::global(cx));
        div()
            .id(self.id)
            .size(px(28.))
            .flex_none()
            .rounded(px(8.))
            .when(self.primary, |s| s.bg(look.dark).text_color(look.on_dark))
            .when(!self.primary, |s| {
                s.bg(look.card)
                    .shadow(look.shadow.clone())
                    .text_color(look.ink)
            })
            .when(self.disabled, |s| s.opacity(0.45))
            .when(!self.disabled, |s| s.cursor(CursorStyle::PointingHand))
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path(self.icon)
                    .size(px(14.))
                    .text_color(if self.primary { look.on_dark } else { look.ink }),
            )
            .when(!self.disabled, |el| {
                el.when_some(self.on_click, |el, cb| {
                    el.on_click(move |_, window, cx| cb(window, cx))
                })
            })
    }
}

/// Right-hand progressive dashboard preview window (`.ui-obw-win`).
#[derive(IntoElement)]
pub struct OnboardingPreview {
    data: OnboardingPreviewData,
    compact_side: bool,
}

impl OnboardingPreview {
    pub fn new(data: OnboardingPreviewData) -> Self {
        Self {
            data,
            compact_side: true,
        }
    }

    pub fn compact_side(mut self, compact: bool) -> Self {
        self.compact_side = compact;
        self
    }
}

fn greeting_text(who: &str, tone: PreviewTone) -> String {
    match tone {
        PreviewTone::Friendly => format!("Hey! I'm {who} – what can I help you with today?"),
        PreviewTone::Neutral => {
            format!("Hi, I'm {who} – ask me anything about our products, plans or your account.")
        }
        PreviewTone::Formal => format!("Good day. I am {who}. How may I assist you?"),
    }
}

fn reply_text(tone: PreviewTone, len: PreviewLength) -> &'static str {
    match (tone, len) {
        (PreviewTone::Friendly, PreviewLength::Short) => "Sure thing – any time!",
        (PreviewTone::Friendly, PreviewLength::Balanced) => {
            "Sure thing! You can switch any time – we'll prorate the difference for you."
        }
        (PreviewTone::Friendly, PreviewLength::Detailed) => {
            "Sure thing! You can switch any time under Settings → Plan. We'll prorate the difference, so you only pay for the days you spent on each plan."
        }
        (PreviewTone::Neutral, PreviewLength::Short) => "Yes, at any time.",
        (PreviewTone::Neutral, PreviewLength::Balanced) => {
            "Yes. You can change your plan at any time; the difference is prorated."
        }
        (PreviewTone::Neutral, PreviewLength::Detailed) => {
            "Yes. You can change your plan at any time under Settings → Plan. The difference is prorated, so you pay only for the days on each plan."
        }
        (PreviewTone::Formal, PreviewLength::Short) => "Certainly, at any time.",
        (PreviewTone::Formal, PreviewLength::Balanced) => {
            "Certainly. Your plan may be changed at any time, and the difference will be prorated accordingly."
        }
        (PreviewTone::Formal, PreviewLength::Detailed) => {
            "Certainly. Your plan may be changed at any time under Settings → Plan. The difference will be prorated, so that you are charged only for the days on each plan."
        }
    }
}

const CHART_BARS: [f32; 28] = [
    0.32, 0.40, 0.36, 0.48, 0.44, 0.56, 0.50, 0.42, 0.60, 0.66, 0.58, 0.70, 0.64, 0.52, 0.60, 0.72,
    0.78, 0.70, 0.62, 0.74, 0.82, 0.76, 0.68, 0.80, 0.86, 0.78, 0.90, 0.84,
];

const NAV_GROUPS: &[&[f32]] = &[
    &[56., 48.],
    &[40., 56.],
    &[60., 52.],
    &[36., 44.],
    &[64., 50., 40.],
];

impl RenderOnce for OnboardingPreview {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = OnboardingLook::from_theme(RiffTheme::global(cx));
        let d = &self.data;
        let sk_bar = |w: f32, h: f32| div().w(px(w)).h(px(h)).rounded(px(4.)).bg(look.sk);
        let sk_sq = || div().size(px(10.)).rounded(px(3.)).bg(look.sk);

        let brand_str = d.brand.as_deref().unwrap_or("");
        let has_brand = !brand_str.is_empty();
        let display_agent: String = d
            .agent_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{brand_str} Assistant"));

        let mut rows: Vec<(SharedString, bool)> =
            d.domains.iter().cloned().map(|s| (s, false)).collect();
        if let Some(p) = &d.pending
            && !p.is_empty()
            && !d.domains.contains(p)
        {
            rows.push((p.clone(), true));
        }

        let scroll_offset = match d.focus {
            PreviewFocus::Top => 0.,
            PreviewFocus::Agent => 24.,
            PreviewFocus::Table => 320.,
            PreviewFocus::Chat => 520.,
        };

        // Mini sidebar
        let side = div()
            .w(px(if self.compact_side { 52. } else { 232. }))
            .flex_none()
            .py(px(10.))
            .px(px(if self.compact_side { 8. } else { 12. }))
            .flex()
            .flex_col()
            .gap(px(22.))
            .child(
                div()
                    .h(px(32.))
                    .px(px(if self.compact_side { 0. } else { 8. }))
                    .flex()
                    .items_center()
                    .when(self.compact_side, |s| s.justify_center())
                    .gap(px(8.))
                    .child(if has_brand {
                        mono_mark(brand_str, 16., &look)
                    } else {
                        div()
                            .size(px(16.))
                            .rounded(px(4.))
                            .bg(look.sk)
                            .into_any_element()
                    })
                    .when(!self.compact_side, |el| {
                        el.child(if has_brand {
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(brand_str.to_owned())
                                .into_any_element()
                        } else {
                            sk_bar(64., 8.).into_any_element()
                        })
                    }),
            )
            .children(NAV_GROUPS.iter().map(|grp| {
                div()
                    .flex()
                    .flex_col()
                    .when(self.compact_side, |s| s.items_center())
                    .gap(px(10.))
                    .when(!self.compact_side, |el| el.child(sk_bar(30., 6.)))
                    .children(grp.iter().map(|&w| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(sk_sq())
                            .when(!self.compact_side, |el| el.child(sk_bar(w + 20., 8.)))
                    }))
            }));

        // KPIs
        let kpis =
            div()
                .flex()
                .gap(px(12.))
                .children([(64., 0), (52., 1), (72., 2)].into_iter().map(|(w, idx)| {
                    let live_pair = if d.live {
                        Some(match idx {
                            0 => (
                                "Knowledge",
                                format!(
                                    "{} {}",
                                    d.domains.len(),
                                    if d.domains.len() == 1 {
                                        "source"
                                    } else {
                                        "sources"
                                    }
                                ),
                            ),
                            1 => ("Conversations", "0".to_owned()),
                            _ => ("Status", "Live".to_owned()),
                        })
                    } else {
                        None
                    };
                    div()
                        .flex_1()
                        .h(px(76.))
                        .p(px(14.))
                        .rounded(px(10.))
                        .bg(look.card)
                        .shadow(look.shadow.clone())
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(if let Some((lbl, _)) = &live_pair {
                            div()
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child(*lbl)
                                .into_any_element()
                        } else {
                            sk_bar(w, 8.).into_any_element()
                        })
                        .child(if let Some((_, val)) = live_pair {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(18.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .when(idx == 2, |el| {
                                    el.child(div().size(px(7.)).rounded(px(999.)).bg(look.green_fg))
                                })
                                .child(val)
                                .into_any_element()
                        } else {
                            sk_bar(44., 16.).into_any_element()
                        })
                }));

        // Your assistant card
        let assistant_sec = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(if has_brand {
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child("Your assistant")
                            .into_any_element()
                    } else {
                        sk_bar(68., 12.).into_any_element()
                    })
                    .child(sk_bar(248., 8.)),
            )
            .child(
                div()
                    .p(px(16.))
                    .rounded(px(10.))
                    .bg(look.card)
                    .shadow(look.shadow.clone())
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(AgentPixelMark::new(if has_brand {
                                brand_str
                            } else {
                                "assistant"
                            }))
                            .child(if has_brand {
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(display_agent.clone())
                                    .into_any_element()
                            } else {
                                sk_bar(120., 8.).into_any_element()
                            })
                            .child(if d.live {
                                div()
                                    .h(px(18.))
                                    .px(px(6.))
                                    .rounded(px(5.))
                                    .bg(look.green_bg)
                                    .text_color(look.green_fg)
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .child(div().size(px(5.)).rounded(px(999.)).bg(look.green_fg))
                                    .child("Live")
                                    .into_any_element()
                            } else {
                                div()
                                    .h(px(18.))
                                    .px(px(6.))
                                    .rounded(px(5.))
                                    .bg(look.line)
                                    .text_color(look.muted)
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .flex()
                                    .items_center()
                                    .child("Draft")
                                    .into_any_element()
                            }),
                    )
                    .child(
                        div()
                            .max_w(px(420.))
                            .min_h(px(52.))
                            .py(px(10.))
                            .px(px(14.))
                            .rounded_tl(px(4.))
                            .rounded_tr(px(12.))
                            .rounded_br(px(12.))
                            .rounded_bl(px(12.))
                            .bg(look.side)
                            .border_1()
                            .border_color(look.line)
                            .flex()
                            .flex_col()
                            .justify_center()
                            .gap(px(8.))
                            .child(if has_brand {
                                let who = d
                                    .agent_name
                                    .as_deref()
                                    .filter(|s| !s.trim().is_empty())
                                    .map(str::to_owned)
                                    .unwrap_or_else(|| format!("the {brand_str} assistant"));
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(20.))
                                    .text_color(look.ink)
                                    .child(greeting_text(&who, d.tone))
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.))
                                    .child(sk_bar(280., 8.))
                                    .child(sk_bar(180., 8.))
                                    .into_any_element()
                            }),
                    )
                    .child(
                        div()
                            .h(px(20.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .when(!d.aliases.is_empty(), |el| {
                                el.child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(look.faint)
                                        .child("Also answers to"),
                                )
                                .children(
                                    d.aliases.iter().take(3).map(|a| {
                                        div()
                                            .h(px(18.))
                                            .px(px(6.))
                                            .rounded(px(5.))
                                            .bg(look.blue_soft)
                                            .text_color(look.blue)
                                            .text_size(px(11.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .flex()
                                            .items_center()
                                            .child(a.clone())
                                    }),
                                )
                            })
                            .when(d.aliases.is_empty(), |el| {
                                el.child(sk_bar(88., 8.)).child(sk_bar(56., 16.))
                            }),
                    ),
            );

        // Conversations chart card
        let chart_sec = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(if has_brand {
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child("Conversations")
                            .into_any_element()
                    } else {
                        sk_bar(68., 12.).into_any_element()
                    })
                    .child(sk_bar(248., 8.)),
            )
            .child(
                div()
                    .p(px(16.))
                    .rounded(px(10.))
                    .bg(look.card)
                    .shadow(look.shadow.clone())
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(sk_sq())
                            .child(sk_bar(88., 8.)),
                    )
                    .child(
                        div()
                            .h(px(112.))
                            .flex()
                            .items_end()
                            .gap(px(12.))
                            .child(
                                div()
                                    .h_full()
                                    .flex()
                                    .flex_col()
                                    .justify_between()
                                    .children((0..5).map(|_| sk_bar(26., 8.))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .h_full()
                                    .flex()
                                    .items_end()
                                    .gap(px(6.))
                                    .children(CHART_BARS.iter().map(|&h| {
                                        div().flex_1().h(relative(h)).rounded_t(px(3.)).bg(look.sk)
                                    })),
                            ),
                    ),
            );

        // Knowledge table card
        let row_count = rows.len().max(6);
        let knowledge_sec = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(if !rows.is_empty() {
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child("Knowledge")
                            .into_any_element()
                    } else {
                        sk_bar(68., 12.).into_any_element()
                    })
                    .child(sk_bar(248., 8.)),
            )
            .child(
                div()
                    .rounded(px(10.))
                    .bg(look.card)
                    .shadow(look.shadow.clone())
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(36.))
                            .bg(look.side)
                            .border_b_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .child(
                                div()
                                    .w(px(44.))
                                    .flex()
                                    .justify_center()
                                    .child(sk_bar(12., 8.)),
                            )
                            .child(div().w(px(200.)).px(px(12.)).child(sk_bar(56., 8.)))
                            .child(div().w(px(120.)).px(px(12.)).child(sk_bar(40., 8.)))
                            .child(div().flex_1().px(px(12.)).child(sk_bar(72., 8.))),
                    )
                    .children((0..row_count).map(|idx| {
                        let entry = rows.get(idx);
                        div()
                            .h(px(34.))
                            .border_b_1()
                            .border_color(look.line)
                            .when(entry.is_some_and(|(_, faint)| *faint), |s| s.opacity(0.45))
                            .flex()
                            .items_center()
                            .child(
                                div()
                                    .w(px(44.))
                                    .flex()
                                    .justify_center()
                                    .child(sk_bar(12., 8.)),
                            )
                            .child(
                                div()
                                    .w(px(200.))
                                    .px(px(12.))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(if let Some((dom, _)) = entry {
                                        let mname = if idx == 0 && has_brand {
                                            brand_str
                                        } else {
                                            dom.as_ref()
                                        };
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .child(mono_mark(mname, 16., &look))
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .text_color(look.ink)
                                                    .child(dom.clone()),
                                            )
                                            .into_any_element()
                                    } else {
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .child(sk_sq())
                                            .child(sk_bar(104., 8.))
                                            .into_any_element()
                                    }),
                            )
                            .child(
                                div()
                                    .w(px(120.))
                                    .px(px(12.))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(if let Some((_, is_faint)) = entry {
                                        if *is_faint {
                                            div()
                                                .h(px(18.))
                                                .px(px(6.))
                                                .rounded(px(5.))
                                                .bg(look.line)
                                                .text_color(look.muted)
                                                .text_size(px(11.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .flex()
                                                .items_center()
                                                .child("Queued")
                                                .into_any_element()
                                        } else {
                                            div()
                                                .h(px(18.))
                                                .px(px(6.))
                                                .rounded(px(5.))
                                                .bg(look.blue_soft)
                                                .text_color(look.blue)
                                                .text_size(px(11.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .flex()
                                                .items_center()
                                                .gap(px(5.))
                                                .child(
                                                    div()
                                                        .size(px(5.))
                                                        .rounded(px(999.))
                                                        .bg(look.blue),
                                                )
                                                .child("Learning")
                                                .into_any_element()
                                        }
                                    } else {
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .child(sk_sq())
                                            .child(sk_bar(52., 8.))
                                            .into_any_element()
                                    }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .px(px(12.))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(sk_sq())
                                    .child(sk_bar(104., 8.)),
                            )
                    })),
            );

        // Test chat card
        let chat_sec = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(if has_brand {
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child("Test chat")
                            .into_any_element()
                    } else {
                        sk_bar(68., 12.).into_any_element()
                    })
                    .child(sk_bar(248., 8.)),
            )
            .child(
                div()
                    .p(px(16.))
                    .rounded(px(10.))
                    .bg(look.card)
                    .shadow(look.shadow.clone())
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(10.))
                            .child(div().mt(px(10.)).child(AgentPixelMark::full()))
                            .child(
                                div()
                                    .py(px(10.))
                                    .px(px(14.))
                                    .rounded_tl(px(4.))
                                    .rounded_tr(px(12.))
                                    .rounded_br(px(12.))
                                    .rounded_bl(px(12.))
                                    .bg(look.card)
                                    .shadow(look.shadow.clone())
                                    .text_size(px(13.))
                                    .text_color(look.ink)
                                    .child("Can I change my plan mid-month?"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(10.))
                            .child(div().mt(px(26.)).child(AgentPixelMark::new(if has_brand {
                                brand_str
                            } else {
                                "assistant"
                            })))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.))
                                    .max_w(px(370.))
                                    .child(
                                        div()
                                            .pl(px(2.))
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.muted)
                                            .child(display_agent),
                                    )
                                    .child(
                                        div()
                                            .py(px(10.))
                                            .px(px(14.))
                                            .rounded_tl(px(4.))
                                            .rounded_tr(px(12.))
                                            .rounded_br(px(12.))
                                            .rounded_bl(px(12.))
                                            .bg(look.side)
                                            .border_1()
                                            .border_color(look.line)
                                            .text_size(px(13.))
                                            .line_height(px(20.))
                                            .text_color(look.ink)
                                            .child(reply_text(d.tone, d.length)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .pl(px(26.))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_size(px(12.))
                            .text_color(look.faint)
                            .when_some(d.handover_to.clone(), |el, target| {
                                el.child("Not sure? It hands over to").child(
                                    div()
                                        .h(px(18.))
                                        .px(px(6.))
                                        .rounded(px(5.))
                                        .bg(look.blue_soft)
                                        .text_color(look.blue)
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .flex()
                                        .items_center()
                                        .child(target),
                                )
                            })
                            .when(d.handover_to.is_none(), |el| {
                                el.child("It answers everything itself")
                            }),
                    ),
            );

        let tabs_labels = ["Overview", "Conversations", "Knowledge", "Settings"];
        let tabs_bar = div()
            .h(px(40.))
            .px(px(20.))
            .border_b_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .gap(px(20.))
            .children([96., 72., 112., 88.].into_iter().enumerate().map(|(i, w)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(sk_sq())
                    .child(if d.live {
                        div()
                            .text_size(px(12.5))
                            .when(i == 0, |s| {
                                s.font_weight(FontWeight::MEDIUM).text_color(look.ink)
                            })
                            .when(i != 0, |s| s.text_color(look.muted))
                            .child(tabs_labels[i])
                            .into_any_element()
                    } else {
                        sk_bar(w, 8.).into_any_element()
                    })
            }));

        div()
            .relative()
            .w(px(1088.))
            .min_h_full()
            .mt(px(-scroll_offset))
            .rounded_tl(px(12.))
            .bg(look.page)
            .shadow(look.shadow.clone())
            .overflow_hidden()
            .flex()
            .flex_row()
            .child(side)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .m(px(8.))
                    .rounded(px(12.))
                    .bg(look.card)
                    .border_1()
                    .border_color(look.line)
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(44.))
                            .px(px(20.))
                            .border_b_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        svg()
                                            .path("icons/panel-left.svg")
                                            .size(px(14.))
                                            .text_color(look.faint),
                                    )
                                    .child(if has_brand {
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child("Overview")
                                            .into_any_element()
                                    } else {
                                        sk_bar(88., 8.).into_any_element()
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        svg()
                                            .path("icons/search.svg")
                                            .size(px(14.))
                                            .text_color(look.faint),
                                    )
                                    .child(
                                        svg()
                                            .path("icons/bell.svg")
                                            .size(px(14.))
                                            .text_color(look.faint),
                                    ),
                            ),
                    )
                    .child(tabs_bar)
                    .child(
                        div()
                            .p(px(20.))
                            .flex()
                            .flex_col()
                            .gap(px(22.))
                            .child(kpis)
                            .child(assistant_sec)
                            .child(chart_sec)
                            .child(knowledge_sec)
                            .child(chat_sec),
                    ),
            )
    }
}

/// Top-level split onboarding wizard frame (`.ui-obw`).
#[derive(IntoElement)]
pub struct OnboardingFrame {
    id: ElementId,
    product: SharedString,
    email: SharedString,
    show_back: bool,
    preview: OnboardingPreviewData,
    width: Option<Pixels>,
    height: Option<Pixels>,
    step_content: AnyElement,
    on_back: Option<FrameActionCallback>,
    on_logout: Option<FrameActionCallback>,
}

impl OnboardingFrame {
    pub fn new(id: impl Into<ElementId>, step_content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            product: "Lumen".into(),
            email: "alex@northwind.com".into(),
            show_back: false,
            preview: OnboardingPreviewData::default(),
            width: None,
            height: None,
            step_content: step_content.into_any_element(),
            on_back: None,
            on_logout: None,
        }
    }

    pub fn product(mut self, product: impl Into<SharedString>) -> Self {
        self.product = product.into();
        self
    }

    pub fn email(mut self, email: impl Into<SharedString>) -> Self {
        self.email = email.into();
        self
    }

    pub fn show_back(mut self, show: bool) -> Self {
        self.show_back = show;
        self
    }

    pub fn preview(mut self, preview: OnboardingPreviewData) -> Self {
        self.preview = preview;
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

    pub fn on_back(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.show_back = true;
        self.on_back = Some(Rc::new(f));
        self
    }

    pub fn on_logout(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_logout = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for OnboardingFrame {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = OnboardingLook::from_theme(theme);
        let id_str = self.id.to_string();
        let compact_side = self.width.is_none_or(|w| w <= px(1280.));
        let narrow = self.width.is_some_and(|w| w <= px(900.));

        let mut fade_bg_clear = look.bg;
        fade_bg_clear.a = 0.;

        let chip_btn = |btn_id: SharedString,
                        icon: &'static str,
                        label: &'static str,
                        cb: Option<FrameActionCallback>| {
            div()
                .id(btn_id)
                .h(px(28.))
                .pl(px(8.))
                .pr(px(10.))
                .rounded(px(6.))
                .bg(look.card)
                .shadow(look.shadow.clone())
                .cursor(CursorStyle::PointingHand)
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .child(svg().path(icon).size(px(14.)).text_color(look.faint))
                .child(label)
                .when_some(cb, |el, cb| {
                    el.on_click(move |_, window, cx| cb(window, cx))
                })
        };

        // Top 56px bar
        let top_bar = div()
            .h(px(56.))
            .flex_none()
            .pl(px(24.))
            .pr(px(20.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                // Geometric Lumen square mark
                div()
                    .size(px(20.))
                    .mr(px(4.))
                    .rounded(px(4.))
                    .bg(look.dark)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().size(px(7.)).rounded(px(2.)).bg(look.bg)),
            )
            .when(self.show_back, |el| {
                el.child(chip_btn(
                    SharedString::from(format!("{id_str}-back")),
                    "icons/arrow-left.svg",
                    "Back",
                    self.on_back,
                ))
            })
            .child(div().flex_1())
            .when(!narrow, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.faint)
                        .child("Logged in as")
                        .child(div().text_color(look.muted).child(self.email.clone())),
                )
            })
            .child(chip_btn(
                SharedString::from(format!("{id_str}-logout")),
                "icons/log-out.svg",
                "Log out",
                self.on_logout,
            ));

        // Middle split
        let middle = div()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .flex_row()
            .child(
                div()
                    .w(if narrow { relative(1.0) } else { relative(0.5) })
                    .h_full()
                    .px(px(40.))
                    .py(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(440.))
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(self.step_content),
                    ),
            )
            .when(!narrow, |el| {
                el.child(
                    div()
                        .relative()
                        .w(relative(0.5))
                        .h_full()
                        .pt(px(24.))
                        .pl(px(8.))
                        .overflow_hidden()
                        .child(OnboardingPreview::new(self.preview).compact_side(compact_side))
                        // Bottom vertical fade veil matching CSS mask-image
                        .child(
                            div()
                                .absolute()
                                .bottom_0()
                                .left_0()
                                .right_0()
                                .h(px(150.))
                                .bg(linear_gradient(
                                    180.,
                                    linear_color_stop(fade_bg_clear, 0.0),
                                    linear_color_stop(look.bg, 1.0),
                                )),
                        ),
                )
            });

        // Bottom 48px footer
        let footer = div()
            .h(px(48.))
            .flex_none()
            .px(px(24.))
            .flex()
            .items_center()
            .gap(px(16.))
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(look.faint)
            .child(format!("© 2026 {}", self.product))
            .child("Terms")
            .child("Privacy");

        div()
            .relative()
            .when_some(self.width, |s, w| s.w(w))
            .when(self.width.is_none(), |s| s.w_full())
            .when_some(self.height, |s, h| s.h(h))
            .when(self.height.is_none(), |s| s.h_full())
            .bg(look.bg)
            .font_family(theme.font_family.clone())
            .text_size(px(13.))
            .text_color(look.ink)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(top_bar)
            .child(middle)
            .child(footer)
    }
}
