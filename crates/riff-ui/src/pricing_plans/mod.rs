//! riff-uiux `PricingPlans`: responsive multi-tier pricing section with
//! Monthly / Yearly segmented billing switch, featured plan ring highlight,
//! usage limits, primary CTA, shared collapsible details with 7 native-sync
//! integration tiles, and included/excluded feature list.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::sync::{Arc, OnceLock};

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, FocusHandle, FontWeight, Hsla, ImageSource,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ObjectFit, ParentElement as _,
    PathBuilder, Pixels, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
    canvas, div, font, img, point, prelude::FluentBuilder as _, px,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::paint::{format_grouped, hex, tabular_figures, tracked_font_text_el};
use crate::theme::RiffTheme;
use style::{Look, NARROW_BP};

const STRIPE_PATH: &str = "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z";

const HUBSPOT_PATH: &str = "M18.164 7.93V5.084a2.198 2.198 0 001.267-1.978v-.067A2.2 2.2 0 0017.238.845h-.067a2.2 2.2 0 00-2.193 2.193v.067a2.196 2.196 0 001.252 1.973l.013.006v2.852a6.22 6.22 0 00-2.969 1.31l.012-.01-7.828-6.095A2.497 2.497 0 104.3 4.656l-.012.006 7.697 5.991a6.176 6.176 0 00-1.038 3.446c0 1.343.425 2.588 1.147 3.607l-.013-.02-2.342 2.343a1.968 1.968 0 00-.58-.095h-.002a2.033 2.033 0 102.033 2.033 1.978 1.978 0 00-.1-.595l.005.014 2.317-2.317a6.247 6.247 0 104.782-11.134l-.036-.005zm-.964 9.378a3.206 3.206 0 113.215-3.207v.002a3.206 3.206 0 01-3.207 3.207z";

const NOTION_PATH: &str = "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z";

const GA_PATHS: [(&str, [f32; 3]); 3] = [
    (
        "M17.5 3.5A2.5 2.5 0 0 1 20 6v12a2.5 2.5 0 0 1-5 0V6a2.5 2.5 0 0 1 2.5-2.5Z",
        [0xe3 as f32 / 255., 0x74 as f32 / 255., 0.0],
    ),
    (
        "M12 10a2.5 2.5 0 0 1 2.5 2.5V18a2.5 2.5 0 0 1-5 0v-5.5A2.5 2.5 0 0 1 12 10Z",
        [0xf9 as f32 / 255., 0xab as f32 / 255., 0.0],
    ),
    (
        "M6.5 15.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5Z",
        [0xf9 as f32 / 255., 0xab as f32 / 255., 0.0],
    ),
];

const GMAIL_PATHS: [(&str, [f32; 3]); 5] = [
    (
        "M3 7.5V18a1.5 1.5 0 0 0 1.5 1.5H7V11.3L3 8.3V7.5Z",
        [0x42 as f32 / 255., 0x85 as f32 / 255., 0xf4 as f32 / 255.],
    ),
    (
        "M17 19.5h2.5A1.5 1.5 0 0 0 21 18V7.5v.8l-4 3v8.2Z",
        [0x34 as f32 / 255., 0xa8 as f32 / 255., 0x53 as f32 / 255.],
    ),
    (
        "M17 11.3V6.1l1.9-1.4A1.8 1.8 0 0 1 21 6.1v2.2l-4 3Z",
        [0xfb as f32 / 255., 0xbc as f32 / 255., 0x04 as f32 / 255.],
    ),
    (
        "M7 11.3V6.1l5 3.8 5-3.8v5.2l-5 3.8-5-3.8Z",
        [0xea as f32 / 255., 0x43 as f32 / 255., 0x35 as f32 / 255.],
    ),
    (
        "M3 8.3V6.1a1.8 1.8 0 0 1 2.1-1.4L7 6.1v5.2l-4-3Z",
        [0xc5 as f32 / 255., 0x22 as f32 / 255., 0x1f as f32 / 255.],
    ),
];

const SLACK_PATHS: [(&str, [f32; 3]); 4] = [
    (
        "M6.5 15a2 2 0 1 1-2-2h2v2Zm1 0a2 2 0 1 1 4 0v5a2 2 0 1 1-4 0v-5Z",
        [0xe0 as f32 / 255., 0x1e as f32 / 255., 0x5a as f32 / 255.],
    ),
    (
        "M9.5 6.5a2 2 0 1 1 2-2v2h-2Zm0 1a2 2 0 1 1 0 4h-5a2 2 0 1 1 0-4h5Z",
        [0x36 as f32 / 255., 0xc5 as f32 / 255., 0xf0 as f32 / 255.],
    ),
    (
        "M17.5 9.5a2 2 0 1 1 2 2h-2v-2Zm-1 0a2 2 0 1 1-4 0v-5a2 2 0 1 1 4 0v5Z",
        [0x2e as f32 / 255., 0xb6 as f32 / 255., 0x7d as f32 / 255.],
    ),
    (
        "M14.5 17.5a2 2 0 1 1-2 2v-2h2Zm0-1a2 2 0 1 1 0-4h5a2 2 0 1 1 0 4h-5Z",
        [0xec as f32 / 255., 0xb2 as f32 / 255., 0x2e as f32 / 255.],
    ),
];

const GCAL_PATHS: [(&str, [f32; 3]); 6] = [
    (
        "M5 3h12v4H7v10H3V5a2 2 0 0 1 2-2Z",
        [0x42 as f32 / 255., 0x85 as f32 / 255., 0xf4 as f32 / 255.],
    ),
    (
        "M17 3h2a2 2 0 0 1 2 2v2h-4V3Z",
        [0x19 as f32 / 255., 0x67 as f32 / 255., 0xd2 as f32 / 255.],
    ),
    (
        "M17 7h4v10h-4V7Z",
        [0xfb as f32 / 255., 0xbc as f32 / 255., 0x04 as f32 / 255.],
    ),
    (
        "M7 17h10v4H7v-4Z",
        [0x34 as f32 / 255., 0xa8 as f32 / 255., 0x53 as f32 / 255.],
    ),
    (
        "M17 17h4l-4 4v-4Z",
        [0xea as f32 / 255., 0x43 as f32 / 255., 0x35 as f32 / 255.],
    ),
    (
        "M3 17h4v4H5a2 2 0 0 1-2-2v-2Z",
        [0x18 as f32 / 255., 0x80 as f32 / 255., 0x38 as f32 / 255.],
    ),
];

/// Billing cadence in [`PricingPlans`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BillingCycle {
    Monthly,
    #[default]
    Yearly,
}

impl BillingCycle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Monthly => "Monthly",
            Self::Yearly => "Yearly",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "monthly" => Some(Self::Monthly),
            "yearly" => Some(Self::Yearly),
            _ => None,
        }
    }
}

/// Built-in icon for a [`PlanLimit`] row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlanLimitIcon {
    Eye,
    Users,
    Folder,
    Sparkles,
    Zap,
    Shield,
    Database,
    Clock,
}

/// One usage limit row inside a [`PricingPlan`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanLimit {
    pub icon: PlanLimitIcon,
    pub label: SharedString,
    pub value: SharedString,
}

impl PlanLimit {
    pub fn new(
        icon: PlanLimitIcon,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        Self {
            icon,
            label: label.into(),
            value: value.into(),
        }
    }
}

/// One feature checklist item inside a [`PricingPlan`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanFeature {
    pub label: SharedString,
    pub included: bool,
}

impl PlanFeature {
    pub fn new(label: impl Into<SharedString>, included: bool) -> Self {
        Self {
            label: label.into(),
            included,
        }
    }
}

/// Monthly and yearly prices for a [`PricingPlan`]. `None` renders `"Custom"`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlanPrice {
    pub monthly: Option<f64>,
    pub yearly: Option<f64>,
}

impl PlanPrice {
    pub fn new(monthly: f64, yearly: f64) -> Self {
        Self {
            monthly: Some(monthly),
            yearly: Some(yearly),
        }
    }

    pub fn custom() -> Self {
        Self {
            monthly: None,
            yearly: None,
        }
    }

    pub fn for_billing(self, billing: BillingCycle) -> Option<f64> {
        match billing {
            BillingCycle::Monthly => self.monthly,
            BillingCycle::Yearly => self.yearly,
        }
    }
}

/// One plan card in [`PricingPlans`].
#[derive(Clone, Debug, PartialEq)]
pub struct PricingPlan {
    pub id: SharedString,
    pub name: SharedString,
    pub badge: Option<SharedString>,
    pub price: PlanPrice,
    pub limits: Vec<PlanLimit>,
    pub cta: SharedString,
    pub sync: Option<SharedString>,
    pub pick: usize,
    pub features: Vec<PlanFeature>,
}

impl PricingPlan {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        price: PlanPrice,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            badge: None,
            price,
            limits: Vec::new(),
            cta: "Start free trial".into(),
            sync: None,
            pick: 0,
            features: Vec::new(),
        }
    }

    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        let b = badge.into();
        self.badge = (!b.is_empty()).then_some(b);
        self
    }

    pub fn limits(mut self, limits: impl IntoIterator<Item = PlanLimit>) -> Self {
        self.limits = limits.into_iter().collect();
        self
    }

    pub fn cta(mut self, cta: impl Into<SharedString>) -> Self {
        self.cta = cta.into();
        self
    }

    pub fn sync(mut self, sync: impl Into<SharedString>) -> Self {
        let s = sync.into();
        self.sync = (!s.is_empty()).then_some(s);
        self
    }

    pub fn pick(mut self, count: usize) -> Self {
        self.pick = count;
        self
    }

    pub fn features(mut self, features: impl IntoIterator<Item = PlanFeature>) -> Self {
        self.features = features.into_iter().collect();
        self
    }
}

/// Built-in 3 sample plans matching riff-uiux's `PricingPlans` defaults.
pub fn default_plans() -> Vec<PricingPlan> {
    vec![
        PricingPlan::new("starter", "Starter", PlanPrice::new(29., 24.))
            .limits([
                PlanLimit::new(PlanLimitIcon::Eye, "Monthly visitors", "10k"),
                PlanLimit::new(PlanLimitIcon::Users, "Seats", "2"),
                PlanLimit::new(PlanLimitIcon::Folder, "Workspaces", "1"),
            ])
            .sync("Hourly")
            .pick(2)
            .features([
                PlanFeature::new("Unlimited dashboards", true),
                PlanFeature::new("Custom domains", false),
                PlanFeature::new("API access", false),
                PlanFeature::new("Scheduled reports", true),
                PlanFeature::new("SSO", false),
                PlanFeature::new("Dedicated onboarding", false),
                PlanFeature::new("Email support", true),
            ]),
        PricingPlan::new("growth", "Growth", PlanPrice::new(99., 79.))
            .badge("Popular")
            .limits([
                PlanLimit::new(PlanLimitIcon::Eye, "Monthly visitors", "100k"),
                PlanLimit::new(PlanLimitIcon::Users, "Seats", "10"),
                PlanLimit::new(PlanLimitIcon::Folder, "Workspaces", "3"),
            ])
            .sync("Every 15 min")
            .pick(4)
            .features([
                PlanFeature::new("Unlimited dashboards", true),
                PlanFeature::new("Custom domains", true),
                PlanFeature::new("API access", true),
                PlanFeature::new("Scheduled reports", true),
                PlanFeature::new("SSO", false),
                PlanFeature::new("Dedicated onboarding", false),
                PlanFeature::new("Chat + Email support", true),
            ]),
        PricingPlan::new("scale", "Scale", PlanPrice::new(249., 199.))
            .limits([
                PlanLimit::new(PlanLimitIcon::Eye, "Monthly visitors", "1M"),
                PlanLimit::new(PlanLimitIcon::Users, "Seats", "Unlimited"),
                PlanLimit::new(PlanLimitIcon::Folder, "Workspaces", "10"),
            ])
            .sync("Real-time")
            .pick(7)
            .features([
                PlanFeature::new("Unlimited dashboards", true),
                PlanFeature::new("Custom domains", true),
                PlanFeature::new("API access", true),
                PlanFeature::new("Scheduled reports", true),
                PlanFeature::new("SSO", false),
                PlanFeature::new("Dedicated onboarding", true),
                PlanFeature::new("Priority support + Slack channel", true),
            ]),
    ]
}

/// Formats a numeric price with either a symbol (e.g. `"$"`) or a 3-letter ISO
/// currency code (e.g. `"EUR"`). Returns `("Custom", false)` for non-numeric prices.
pub(crate) fn format_price(amount: Option<f64>, currency: &str) -> (String, bool) {
    let Some(val) = amount.filter(|v| v.is_finite()) else {
        return ("Custom".to_owned(), false);
    };
    let cur = currency.trim();
    let prefix = if cur.len() == 3 && cur.chars().all(|c| c.is_ascii_alphabetic()) {
        match cur.to_ascii_uppercase().as_str() {
            "USD" => "$".to_owned(),
            "EUR" => "€".to_owned(),
            "GBP" => "£".to_owned(),
            "JPY" | "CNY" => "¥".to_owned(),
            "CAD" => "CA$".to_owned(),
            "AUD" => "A$".to_owned(),
            "CHF" => "CHF ".to_owned(),
            other => format!("{other} "),
        }
    } else if cur.is_empty() {
        "$".to_owned()
    } else {
        cur.to_owned()
    };

    let neg = val < 0.0;
    let abs = val.abs();
    let num = if (abs - abs.round()).abs() < 1e-6 {
        format_grouped(abs.round() as u64)
    } else {
        let whole = abs.trunc() as u64;
        let cents = ((abs - whole as f64) * 100.0).round() as u64;
        format!("{}.{:02}", format_grouped(whole), cents)
    };
    let sign = if neg { "-" } else { "" };
    (format!("{sign}{prefix}{num}"), true)
}

pub(crate) fn plan_columns(count: usize, narrow: bool) -> usize {
    if narrow || count <= 1 {
        1
    } else if count == 4 {
        2
    } else {
        count.min(3)
    }
}

pub(crate) fn grid_max_width(cols: usize, narrow: bool) -> Pixels {
    if narrow {
        px(420.)
    } else {
        px((1152.0 + 16.0) / 3.0 * (cols.max(1) as f32) - 16.0)
    }
}

/* ---------- Vector rasterization for the 7 native sync app icons ---------- */

fn over_pm(dst: &mut [f32; 4], rgb: [f32; 3], a: f32) {
    if a <= 0.0 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = rgb[0] * a + dst[0] * inv;
    dst[1] = rgb[1] * a + dst[1] * inv;
    dst[2] = rgb[2] * a + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}

fn pm_to_image(pm: &[[f32; 4]], size: u32) -> Arc<RenderImage> {
    let mut bgra = vec![0u8; pm.len() * 4];
    for (i, &[r, g, b, a]) in pm.iter().enumerate() {
        if a <= 1e-4 {
            continue;
        }
        let inv = 1.0 / a;
        let p = i * 4;
        bgra[p] = ((b * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 1] = ((g * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 2] = ((r * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    let img = RgbaImage::from_raw(size, size, bgra).expect("valid icon buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn raster_multi(paths: &[(&str, [f32; 3])]) -> Arc<RenderImage> {
    let size = 64u32;
    let scale = size as f32 / 24.0;
    let xform = Transform::scale(scale, scale);
    let mut pm = vec![[0.0f32; 4]; (size * size) as usize];
    let mut mask = vec![0u8; (size * size) as usize];
    for &(d, rgb) in paths {
        mask.fill(0);
        Mask::new(d)
            .size(size, size)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut mask, None);
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
            }
        }
    }
    pm_to_image(&pm, size)
}

#[derive(Clone, Copy)]
enum SyncApp {
    GoogleAnalytics,
    Stripe,
    Gmail,
    Slack,
    GoogleCalendar,
    HubSpot,
    Notion,
}

impl SyncApp {
    const ALL: [Self; 7] = [
        Self::GoogleAnalytics,
        Self::Stripe,
        Self::Gmail,
        Self::Slack,
        Self::GoogleCalendar,
        Self::HubSpot,
        Self::Notion,
    ];

    fn image(self, dark: bool) -> Arc<RenderImage> {
        match self {
            Self::GoogleAnalytics => {
                static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
                IMG.get_or_init(|| raster_multi(&GA_PATHS)).clone()
            }
            Self::Stripe => {
                static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
                IMG.get_or_init(|| raster_multi(&[(STRIPE_PATH, [1.0, 1.0, 1.0])]))
                    .clone()
            }
            Self::Gmail => {
                static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
                IMG.get_or_init(|| raster_multi(&GMAIL_PATHS)).clone()
            }
            Self::Slack => {
                static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
                IMG.get_or_init(|| raster_multi(&SLACK_PATHS)).clone()
            }
            Self::GoogleCalendar => {
                static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
                IMG.get_or_init(|| raster_multi(&GCAL_PATHS)).clone()
            }
            Self::HubSpot => {
                static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
                IMG.get_or_init(|| {
                    raster_multi(&[(HUBSPOT_PATH, [1.0, 0x7a as f32 / 255., 0x59 as f32 / 255.])])
                })
                .clone()
            }
            Self::Notion => {
                static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
                static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
                let slot = if dark { &DARK } else { &LIGHT };
                let rgb = if dark {
                    [0.92, 0.92, 0.93]
                } else {
                    [0.09, 0.09, 0.09]
                };
                slot.get_or_init(|| raster_multi(&[(NOTION_PATH, rgb)]))
                    .clone()
            }
        }
    }
}

fn sync_apps_row(look: &Look) -> AnyElement {
    let mut row = div().mt(px(8.)).flex().items_center().gap(px(8.));
    for app in SyncApp::ALL {
        let is_stripe = matches!(app, SyncApp::Stripe);
        row = row.child(
            div()
                .flex_none()
                .w(px(28.))
                .h(px(28.))
                .rounded(px(7.))
                .bg(if is_stripe { hex(0x635bff) } else { look.tile })
                .border_1()
                .border_color(if is_stripe {
                    look.tile_filled_ring
                } else {
                    look.tile_ring
                })
                .flex()
                .items_center()
                .justify_center()
                .child(
                    img(ImageSource::Render(app.image(look.dark)))
                        .flex_none()
                        .w(px(15.))
                        .h(px(15.))
                        .object_fit(ObjectFit::Contain),
                ),
        );
    }
    row.into_any_element()
}

/* ---------- Stroke icons for limits, features, and chevron ---------- */

fn limit_icon_el(kind: PlanLimitIcon, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let stroke_circle = |cx: f32, cy: f32, r: f32, w: &mut Window| {
                        let mut pb = PathBuilder::stroke(px(1.3));
                        for i in 0..=20 {
                            let a = (i as f32 / 20.0) * std::f32::consts::TAU;
                            let p = pt(cx + a.cos() * r, cy + a.sin() * r);
                            if i == 0 {
                                pb.move_to(p);
                            } else {
                                pb.line_to(p);
                            }
                        }
                        if let Ok(p) = pb.build() {
                            w.paint_path(p, color);
                        }
                    };
                    match kind {
                        PlanLimitIcon::Eye => {
                            let mut top = PathBuilder::stroke(px(1.3));
                            top.move_to(pt(1.5, 8.0));
                            top.curve_to(pt(14.5, 8.0), pt(8.0, 2.2));
                            if let Ok(p) = top.build() {
                                window.paint_path(p, color);
                            }
                            let mut bot = PathBuilder::stroke(px(1.3));
                            bot.move_to(pt(1.5, 8.0));
                            bot.curve_to(pt(14.5, 8.0), pt(8.0, 13.8));
                            if let Ok(p) = bot.build() {
                                window.paint_path(p, color);
                            }
                            stroke_circle(8.0, 8.0, 2.2, window);
                        }
                        PlanLimitIcon::Users => {
                            stroke_circle(6.2, 5.2, 2.4, window);
                            let mut arc = PathBuilder::stroke(px(1.3));
                            arc.move_to(pt(1.8, 13.5));
                            arc.curve_to(pt(10.6, 13.5), pt(6.2, 8.8));
                            if let Ok(p) = arc.build() {
                                window.paint_path(p, color);
                            }
                            stroke_circle(11.3, 5.6, 1.8, window);
                            let mut arc2 = PathBuilder::stroke(px(1.3));
                            arc2.move_to(pt(11.2, 10.2));
                            arc2.curve_to(pt(14.4, 13.5), pt(13.4, 10.4));
                            if let Ok(p) = arc2.build() {
                                window.paint_path(p, color);
                            }
                        }
                        PlanLimitIcon::Folder => {
                            let mut pb = PathBuilder::stroke(px(1.3));
                            pb.move_to(pt(2.0, 4.0));
                            pb.line_to(pt(6.2, 4.0));
                            pb.line_to(pt(7.6, 5.8));
                            pb.line_to(pt(14.0, 5.8));
                            pb.line_to(pt(14.0, 12.8));
                            pb.line_to(pt(2.0, 12.8));
                            pb.close();
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        PlanLimitIcon::Sparkles => {
                            let mut pb = PathBuilder::stroke(px(1.3));
                            pb.move_to(pt(8.0, 2.0));
                            pb.line_to(pt(9.6, 6.4));
                            pb.line_to(pt(14.0, 8.0));
                            pb.line_to(pt(9.6, 9.6));
                            pb.line_to(pt(8.0, 14.0));
                            pb.line_to(pt(6.4, 9.6));
                            pb.line_to(pt(2.0, 8.0));
                            pb.line_to(pt(6.4, 6.4));
                            pb.close();
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        PlanLimitIcon::Zap => {
                            let mut pb = PathBuilder::stroke(px(1.3));
                            pb.move_to(pt(9.0, 1.8));
                            pb.line_to(pt(3.5, 9.0));
                            pb.line_to(pt(8.0, 9.0));
                            pb.line_to(pt(7.0, 14.2));
                            pb.line_to(pt(12.5, 7.0));
                            pb.line_to(pt(8.0, 7.0));
                            pb.close();
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        PlanLimitIcon::Shield => {
                            let mut pb = PathBuilder::stroke(px(1.3));
                            pb.move_to(pt(8.0, 2.0));
                            pb.line_to(pt(13.2, 4.2));
                            pb.line_to(pt(13.2, 8.2));
                            pb.curve_to(pt(8.0, 14.0), pt(12.0, 12.2));
                            pb.curve_to(pt(2.8, 8.2), pt(4.0, 12.2));
                            pb.line_to(pt(2.8, 4.2));
                            pb.close();
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        PlanLimitIcon::Database => {
                            let mut pb = PathBuilder::stroke(px(1.3));
                            pb.move_to(pt(3.0, 4.5));
                            pb.line_to(pt(13.0, 4.5));
                            pb.line_to(pt(13.0, 11.5));
                            pb.line_to(pt(3.0, 11.5));
                            pb.close();
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                            let mut mid = PathBuilder::stroke(px(1.3));
                            mid.move_to(pt(3.0, 8.0));
                            mid.line_to(pt(13.0, 8.0));
                            if let Ok(p) = mid.build() {
                                window.paint_path(p, color);
                            }
                        }
                        PlanLimitIcon::Clock => {
                            stroke_circle(8.0, 8.0, 5.8, window);
                            let mut hands = PathBuilder::stroke(px(1.3));
                            hands.move_to(pt(8.0, 4.6));
                            hands.line_to(pt(8.0, 8.0));
                            hands.line_to(pt(10.6, 9.6));
                            if let Ok(p) = hands.build() {
                                window.paint_path(p, color);
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn feature_check_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.6));
                    pb.move_to(pt(3.5, 8.5));
                    pb.line_to(pt(6.5, 11.5));
                    pb.line_to(pt(12.5, 4.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn feature_minus_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.6));
                    pb.move_to(pt(3.5, 8.0));
                    pb.line_to(pt(12.5, 8.0));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn toggle_chevron_icon(open: bool, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        let yy = if open { y } else { 16.0 - y };
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (yy / 16.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.4));
                    pb.move_to(pt(4.5, 10.0));
                    pb.line_to(pt(8.0, 6.5));
                    pb.line_to(pt(11.5, 10.0));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

type SelectCb = Arc<dyn Fn(&PricingPlan, BillingCycle, &mut Window, &mut App)>;

struct PlansState {
    billing: BillingCycle,
    details_open: bool,
    monthly_focus: FocusHandle,
    yearly_focus: FocusHandle,
    root_width: Cell<Pixels>,
}

/// Multi-tier SaaS pricing section with billing cycle toggle, featured plan
/// highlight, collapsible integration & feature details, and responsive layout.
#[derive(IntoElement)]
pub struct PricingPlans {
    id: ElementId,
    title: SharedString,
    subtitle: SharedString,
    plans: Vec<PricingPlan>,
    default_billing: BillingCycle,
    currency: SharedString,
    width: Option<Pixels>,
    on_select: Option<SelectCb>,
}

impl PricingPlans {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            title: "Choose your plan".into(),
            subtitle: "Find the right plan for your team. Start with a 14-day free trial.".into(),
            plans: default_plans(),
            default_billing: BillingCycle::Yearly,
            currency: "$".into(),
            width: None,
            on_select: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    pub fn plans(mut self, plans: impl IntoIterator<Item = PricingPlan>) -> Self {
        self.plans = plans.into_iter().collect();
        self
    }

    pub fn default_billing(mut self, billing: BillingCycle) -> Self {
        self.default_billing = billing;
        self
    }

    pub fn currency(mut self, currency: impl Into<SharedString>) -> Self {
        self.currency = currency.into();
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_select(
        mut self,
        cb: impl Fn(&PricingPlan, BillingCycle, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Arc::new(cb));
        self
    }
}

impl RenderOnce for PricingPlans {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let init_billing = self.default_billing;

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                PlansState {
                    billing: init_billing,
                    details_open: true,
                    monthly_focus: cx.focus_handle(),
                    yearly_focus: cx.focus_handle(),
                    root_width: Cell::new(px(0.)),
                }
            });

        let (billing, details_open, monthly_focus, yearly_focus, measured_w) = {
            let s = state.read(cx);
            (
                s.billing,
                s.details_open,
                s.monthly_focus.clone(),
                s.yearly_focus.clone(),
                s.root_width.get(),
            )
        };

        let eff_w = self.width.unwrap_or(measured_w);
        let narrow = eff_w > px(0.) && eff_w < NARROW_BP;

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let mut title_font = font(theme.font_family.clone());
        title_font.weight = FontWeight::SEMIBOLD;
        let title_el = tracked_font_text_el(
            self.title,
            title_font,
            px(20.),
            px(26.),
            px(20. * -0.02),
            look.ink,
            window,
        );

        let header = div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .child(title_el)
            .child(
                div()
                    .mt(px(6.))
                    .text_size(px(16.))
                    .line_height(px(22.))
                    .text_color(look.muted)
                    .text_center()
                    .child(self.subtitle),
            );

        // Monthly / Yearly segmented radio group switch
        let mut switch_el = div()
            .id(ElementId::from((self.id.clone(), "billing-switch")))
            .role(Role::RadioGroup)
            .aria_label("Billing period")
            .mt(px(20.))
            .mx_auto()
            .p(px(3.))
            .rounded(look.switch_radius)
            .bg(look.switch_bg)
            .flex()
            .items_center();

        for cycle in [BillingCycle::Monthly, BillingCycle::Yearly] {
            let active = billing == cycle;
            let st_btn = state.clone();
            let st_key = state.clone();
            let fh = match cycle {
                BillingCycle::Monthly => monthly_focus.clone(),
                BillingCycle::Yearly => yearly_focus.clone(),
            };
            let other_fh = match cycle {
                BillingCycle::Monthly => yearly_focus.clone(),
                BillingCycle::Yearly => monthly_focus.clone(),
            };
            let other_cycle = match cycle {
                BillingCycle::Monthly => BillingCycle::Yearly,
                BillingCycle::Yearly => BillingCycle::Monthly,
            };

            switch_el = switch_el.child(
                div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("bill-{}", cycle.label()),
                    )))
                    .role(Role::RadioButton)
                    .aria_label(cycle.label())
                    .aria_toggled(if active {
                        gpui_kit::accesskit::Toggled::True
                    } else {
                        gpui_kit::accesskit::Toggled::False
                    })
                    .track_focus(&fh)
                    .min_w(px(68.))
                    .h(px(30.))
                    .px(px(12.))
                    .rounded(look.thumb_radius)
                    .when(active, |d| {
                        d.bg(look.thumb)
                            .shadow(look.thumb_shadow.clone())
                            .text_color(look.ink)
                    })
                    .when(!active, |d| d.text_color(look.muted))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .whitespace_nowrap()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_btn.update(cx, |s, cx| {
                            if s.billing != cycle {
                                s.billing = cycle;
                                cx.notify();
                            }
                        });
                    })
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        if matches!(ev.keystroke.key.as_str(), "left" | "right" | "up" | "down") {
                            cx.stop_propagation();
                            other_fh.focus(window, cx);
                            st_key.update(cx, |s, cx| {
                                s.billing = other_cycle;
                                cx.notify();
                            });
                        }
                    })
                    .child(cycle.label())
                    .test_support(),
            );
        }

        // Plans grid or empty note
        let plans_section: AnyElement = if self.plans.is_empty() {
            div()
                .mt(px(24.))
                .w_full()
                .flex()
                .justify_center()
                .text_size(px(14.))
                .line_height(px(20.))
                .text_color(look.muted)
                .child("No plans available.")
                .into_any_element()
        } else {
            let cols = plan_columns(self.plans.len(), narrow);
            let max_w = grid_max_width(cols, narrow);
            let mut card_els: Vec<AnyElement> = Vec::with_capacity(self.plans.len());

            for plan in &self.plans {
                let featured = plan.badge.is_some();
                let (price_str, is_numeric) =
                    format_price(plan.price.for_billing(billing), self.currency.as_ref());

                let name_row = div()
                    .w_full()
                    .mb(px(8.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(22.))
                            .text_color(look.text)
                            .child(plan.name.clone()),
                    )
                    .when_some(plan.badge.clone(), |d, badge| {
                        d.child(
                            div()
                                .flex_none()
                                .px(px(8.))
                                .py(px(1.))
                                .rounded_full()
                                .bg(look.accent_soft)
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(px(18.))
                                .text_color(look.accent_text)
                                .child(badge),
                        )
                    });

                let price_row = div()
                    .w_full()
                    .mb(px(10.))
                    .flex()
                    .items_baseline()
                    .gap(px(4.))
                    .line_height(px(20.))
                    .child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(20.))
                            .text_color(look.ink)
                            .child(price_str),
                    )
                    .when(is_numeric, |d| {
                        d.child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(px(20.))
                                .text_color(look.text)
                                .child("/per month"),
                        )
                    });

                let rule = div().w_full().h(px(1.)).mb(px(16.)).bg(look.line);

                let mut limits_col = div().w_full().mb(px(16.)).flex().flex_col().gap(px(12.));
                for lim in &plan.limits {
                    limits_col = limits_col.child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.text)
                                    .child(limit_icon_el(lim.icon, look.text))
                                    .child(lim.label.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .font(tnum_font.clone())
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(look.ink)
                                    .child(lim.value.clone()),
                            ),
                    );
                }

                let on_sel = self.on_select.clone();
                let plan_cb = plan.clone();
                let cta_btn = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("cta-{}", plan.id),
                    )))
                    .role(Role::Button)
                    .aria_label(SharedString::from(format!("{} — {}", plan.name, plan.cta)))
                    .w_full()
                    .h(px(28.))
                    .rounded(look.cta_radius)
                    .bg(look.primary)
                    .shadow(look.cta_shadow.clone())
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.on_primary)
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if let Some(cb) = &on_sel {
                            cb(&plan_cb, billing, window, cx);
                        }
                    })
                    .child(plan.cta.clone())
                    .test_support();

                let st_det = state.clone();
                let toggle_label = if details_open {
                    "Hide details"
                } else {
                    "Show details"
                };
                let toggle_btn = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("toggle-{}", plan.id),
                    )))
                    .role(Role::Button)
                    .aria_label(SharedString::from(format!(
                        "{toggle_label} for {}",
                        plan.name
                    )))
                    .aria_toggled(if details_open {
                        gpui_kit::accesskit::Toggled::True
                    } else {
                        gpui_kit::accesskit::Toggled::False
                    })
                    .h(px(24.))
                    .mt(px(8.))
                    .mx_auto()
                    .px(px(8.))
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(4.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.text)
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_det.update(cx, |s, cx| {
                            s.details_open = !s.details_open;
                            cx.notify();
                        });
                    })
                    .child(toggle_label)
                    .child(toggle_chevron_icon(details_open, look.text))
                    .test_support();

                let details_el = details_open.then(|| {
                    let has_sync = plan.sync.is_some() || plan.pick > 0;
                    let mut inner = div()
                        .w_full()
                        .pt(px(16.))
                        .flex()
                        .flex_col()
                        .child(div().w_full().h(px(1.)).mb(px(16.)).bg(look.line));

                    if has_sync {
                        let pick_n = plan.pick.min(7);
                        inner = inner
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .line_height(px(12.))
                                            .text_color(look.text)
                                            .child("INTEGRATIONS"),
                                    )
                                    .when_some(plan.sync.clone(), |d, sync_lbl| {
                                        d.child(
                                            div()
                                                .px(px(6.))
                                                .py(px(2.))
                                                .rounded(px(6.))
                                                .bg(look.wash)
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.text)
                                                .child(sync_lbl),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .mt(px(10.))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .px(px(6.))
                                            .rounded(px(6.))
                                            .bg(look.accent_soft)
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .line_height(px(18.))
                                            .text_color(look.accent_text)
                                            .child("Native sync"),
                                    )
                                    .when(pick_n > 0, |d| {
                                        d.child(
                                            div()
                                                .font(tnum_font.clone())
                                                .text_size(px(12.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.text)
                                                .child(format!("Choose {pick_n} of 7")),
                                        )
                                    }),
                            )
                            .child(sync_apps_row(&look));
                    }

                    if !plan.features.is_empty() {
                        let mut feats = div()
                            .w_full()
                            .when(has_sync, |d| d.mt(px(20.)))
                            .flex()
                            .flex_col()
                            .gap(px(8.));
                        for feat in &plan.features {
                            feats = feats.child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .line_height(px(20.))
                                    .child(if feat.included {
                                        feature_check_icon(look.text)
                                    } else {
                                        feature_minus_icon(look.faint)
                                    })
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_color(if feat.included {
                                                look.ink
                                            } else {
                                                look.faint
                                            })
                                            .child(feat.label.clone()),
                                    ),
                            );
                        }
                        inner = inner.child(feats);
                    }
                    inner
                });

                let card = div()
                    .w_full()
                    .p(px(16.))
                    .bg(look.card)
                    .border_1()
                    .border_color(if featured {
                        look.featured_border
                    } else {
                        look.line
                    })
                    .rounded(look.card_radius)
                    .when(featured, |d| d.shadow(look.featured_shadow.clone()))
                    .flex()
                    .flex_col()
                    .child(name_row)
                    .child(price_row)
                    .child(rule)
                    .when(!plan.limits.is_empty(), |d| d.child(limits_col))
                    .child(cta_btn)
                    .child(toggle_btn)
                    .when_some(details_el, |d, det| d.child(det))
                    .into_any_element();

                card_els.push(card);
            }

            let mut grid = div()
                .mt(px(24.))
                .mx_auto()
                .w_full()
                .max_w(max_w)
                .flex()
                .flex_col()
                .gap(px(16.));

            let mut it = card_els.into_iter();
            loop {
                let mut row_items: Vec<AnyElement> = Vec::with_capacity(cols);
                for _ in 0..cols {
                    if let Some(el) = it.next() {
                        row_items.push(el);
                    }
                }
                if row_items.is_empty() {
                    break;
                }
                let missing = cols - row_items.len();
                let mut row = div().w_full().flex().items_start().gap(px(16.));
                for el in row_items {
                    row = row.child(div().flex_1().min_w_0().child(el));
                }
                for _ in 0..missing {
                    row = row.child(div().flex_1().min_w_0());
                }
                grid = grid.child(row);
            }
            grid.into_any_element()
        };

        let st_root = state;
        let width_probe = canvas(
            move |b, window, cx| {
                let prev = st_root.read(cx).root_width.get();
                if (prev - b.size.width).abs() > px(0.5) {
                    st_root.update(cx, |s, _| s.root_width.set(b.size.width));
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        div()
            .id(self.id)
            .relative()
            .w_full()
            .when_some(self.width, |d, w| d.w(w))
            .pt(px(48.))
            .px(px(16.))
            .pb(px(56.))
            .bg(look.page)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(width_probe)
            .child(header)
            .child(switch_el)
            .child(plans_section)
    }
}
